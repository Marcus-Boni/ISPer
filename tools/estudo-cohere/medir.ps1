<#
.SYNOPSIS
  E0 do Cohere Transcribe 2: mede o Whisper do ISPer e o Cohere no mesmo corpus.

.DESCRIPTION
  Protocolo e critério: docs/estudos/cohere-e0-protocolo.md (fixados antes de rodar).

  A pasta do corpus (nunca no repositório) tem:
    reuniao-*.wav + reuniao-*.ref.txt   trechos de 10 min, 16 kHz mono, e a referência corrigida
    ditado-NN.wav + ditados.txt         um ditado por arquivo; a linha NN do txt é o texto lido
    glossario.txt                        o dicionário pessoal, um termo por linha (opcional)

  Para cada reunião: o turbo e o large pelo `isper-cli bench --config final`
  (VAD, beam 5, contexto, glossário no prompt); o Cohere 2B e o Nano nas MESMAS
  janelas do turbo; o 2B também com o fatiador próprio (áudio inteiro). Para os
  ditados: o turbo pelo `isper-cli file` (o mesmo transcribe() e o mesmo prompt
  do ditado do app) e o Cohere no arquivo inteiro.

  Tudo é pontuado pelo `isper-cli score`, sem e com a correção do glossário.
  O WER do corpus é somado (todas as referências contra todas as hipóteses),
  não a média das médias. Resultados em <corpus>\resultados\resumo.md.

.EXAMPLE
  .\tools\estudo-cohere\medir.ps1 -Corpus "$env:USERPROFILE\Documents\ISPer\Estudo-Cohere\corpus"
#>
param(
  [Parameter(Mandatory = $true)][string]$Corpus,
  [string]$IsperCli = "$env:TEMP\ist\release\isper-cli.exe",
  [string]$Runner = "$env:TEMP\istc\release\estudo-cohere.exe",
  [string]$Cohere = "$env:USERPROFILE\Documents\ISPer\Estudo-Cohere\modelos",
  [string]$Whisper = "$env:LOCALAPPDATA\com.isper.desktop\models"
)
$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding $false

$modelos = @{
  'turbo'       = Join-Path $Whisper 'ggml-large-v3-turbo-q5_0.bin'
  'large'       = Join-Path $Whisper 'ggml-large-v3-q5_0.bin'
  'cohere-2b'   = Join-Path $Cohere 'cohere-transcribe-2.0-Q5_K_M.gguf'
  'cohere-nano' = Join-Path $Cohere 'cohere-transcribe-2.0-nano-Q8_0.gguf'
}
foreach ($p in @($IsperCli, $Runner) + $modelos.Values) {
  if (-not (Test-Path $p)) { throw "não encontrado: $p" }
}
$res = Join-Path $Corpus 'resultados'
New-Item -ItemType Directory -Force $res | Out-Null
$glossario = Join-Path $Corpus 'glossario.txt'
$gArgs = @()
if (Test-Path $glossario) { $gArgs = @('--glossary', $glossario) }

function Read-Text([string]$p) { [System.IO.File]::ReadAllText($p, $utf8).Trim([char]0xFEFF).Trim() }
function Write-Text([string]$p, [string]$t) { [System.IO.File]::WriteAllText($p, $t + "`n", $utf8) }
function Assert-Ok([string]$o) { if ($LASTEXITCODE -ne 0) { throw "$o falhou (código $LASTEXITCODE)" } }

# WER/CER/termos de um par de arquivos.
function Get-Score([string]$ref, [string]$hyp, [switch]$Glossario) {
  $a = @('score', '--reference', $ref, '--hypothesis', $hyp)
  if ($Glossario) { $a += $gArgs }
  $out = & $IsperCli @a
  Assert-Ok 'score'
  $s = [ordered]@{ wer = $null; termos = '' }
  foreach ($l in $out) {
    if ($l -match '^WER ([\d.]+)%') { $s.wer = [double]$Matches[1] }
    if ($l -match 'termos do glossário: (\d+/\d+)') { $s.termos = $Matches[1] }
  }
  $s
}

# Frase repetida em sequência (o laço que o Cohere pode ter): 3+ vezes seguidas.
function Get-Lacos([string]$t) {
  ([regex]::Matches($t, '(?i)\b(\w+(?:\W+\w+){2,8}?)(?:\W+\1\b){2,}')).Count
}

$tempos = @{}
function Add-Tempo([string]$motor, [double]$s) { $tempos[$motor] = $s + [double]$tempos[$motor] }

# ---- Reuniões ----------------------------------------------------------------
$reunioes = @(Get-ChildItem $Corpus -Filter 'reuniao-*.wav' | Sort-Object Name |
  Where-Object { Test-Path ($_.FullName -replace '\.wav$', '.ref.txt') })
$motoresR = @('turbo', 'large', 'cohere-2b', 'cohere-nano', 'cohere-2b-inteiro')
foreach ($m in $motoresR) { New-Item -ItemType Directory -Force (Join-Path $res $m) | Out-Null }

foreach ($r in $reunioes) {
  $nome = $r.BaseName
  Write-Host "== $nome"
  foreach ($w in @('turbo', 'large')) {
    $dir = Join-Path $res "$w\$nome"
    $t = Measure-Command {
      & $IsperCli --model $modelos[$w] bench $r.FullName --config final --no-diarize --out $dir @gArgs | Out-Null
      Assert-Ok "bench $w"
    }
    Add-Tempo $w $t.TotalSeconds
    Copy-Item (Join-Path $dir 'final.raw.txt') (Join-Path $res "$w\$nome.txt") -Force
  }
  $janelas = Join-Path $res "turbo\$nome\final.windows.json"
  foreach ($c in @(
      @('cohere-2b', $modelos['cohere-2b'], @('--janelas', $janelas)),
      @('cohere-nano', $modelos['cohere-nano'], @('--janelas', $janelas)),
      @('cohere-2b-inteiro', $modelos['cohere-2b'], @()))) {
    $extra = $c[2]
    $t = Measure-Command {
      & $Runner $c[1] $r.FullName (Join-Path $res "$($c[0])\$nome.txt") @extra
      Assert-Ok "estudo-cohere $($c[0])"
    }
    Add-Tempo $c[0] $t.TotalSeconds
  }
}

# ---- Ditados -----------------------------------------------------------------
$ditados = @()
if (Test-Path (Join-Path $Corpus 'ditados.txt')) {
  $linhas = @((Read-Text (Join-Path $Corpus 'ditados.txt')) -split "`r?`n" | ForEach-Object { $_.Trim() })
  for ($i = 0; $i -lt $linhas.Count; $i++) {
    $wav = Join-Path $Corpus ('ditado-{0:D2}.wav' -f ($i + 1))
    if ($linhas[$i] -and (Test-Path $wav)) { $ditados += , @($wav, $linhas[$i]) }
  }
}
$motoresD = @('turbo', 'cohere-2b', 'cohere-nano')
$hypD = @{}
foreach ($m in $motoresD) { $hypD[$m] = New-Object System.Collections.Generic.List[string] }
$tmp = Join-Path $res 'ditado.tmp.txt'
foreach ($d in $ditados) {
  Write-Host "== $(Split-Path $d[0] -Leaf)"
  $t = Measure-Command {
    $out = & $IsperCli --model $modelos['turbo'] file $d[0] @gArgs
    Assert-Ok 'file'
  }
  Add-Tempo 'ditado-turbo' $t.TotalSeconds
  $hypD['turbo'].Add((($out | Where-Object { $_ -like '>> *' } | Select-Object -Last 1) -replace '^>> ', ''))
  foreach ($c in @('cohere-2b', 'cohere-nano')) {
    $t = Measure-Command { & $Runner $modelos[$c] $d[0] $tmp; Assert-Ok "estudo-cohere $c" }
    Add-Tempo "ditado-$c" $t.TotalSeconds
    $hypD[$c].Add((Read-Text $tmp) -replace "`r?`n", ' ')
  }
}

# ---- Placar ------------------------------------------------------------------
$md = New-Object System.Text.StringBuilder
[void]$md.AppendLine("# E0 do Cohere — resultado ($(Get-Date -Format 'dd/MM/yyyy HH:mm'))`n")
[void]$md.AppendLine("$($reunioes.Count) reunião(ões), $($ditados.Count) ditado(s). WER somado; 'glossário' = depois da correção pós-ASR, igual para todos.`n")

if ($reunioes.Count) {
  $refAll = Join-Path $res 'reunioes.ref.txt'
  Write-Text $refAll (($reunioes | ForEach-Object { Read-Text ($_.FullName -replace '\.wav$', '.ref.txt') }) -join "`n")
  [void]$md.AppendLine('## Reuniões (canal dos participantes)')
  [void]$md.AppendLine("`n| motor | WER | WER com glossário | termos | laços | tempo (s) |`n|---|---|---|---|---|---|")
  foreach ($m in $motoresR) {
    $hypAll = Join-Path $res "$m.reunioes.txt"
    $texto = ($reunioes | ForEach-Object { Read-Text (Join-Path $res "$m\$($_.BaseName).txt") }) -join "`n"
    Write-Text $hypAll $texto
    $a = Get-Score $refAll $hypAll
    $b = Get-Score $refAll $hypAll -Glossario
    [void]$md.AppendLine("| $m | $($a.wer)% | $($b.wer)% | $($b.termos) | $(Get-Lacos $texto) | $([math]::Round([double]$tempos[$m])) |")
  }
  [void]$md.AppendLine("`n### Por reunião (WER com glossário)`n")
  [void]$md.AppendLine("| reunião | $($motoresR -join ' | ') |`n|---$('|---' * $motoresR.Count)|")
  foreach ($r in $reunioes) {
    $ref = $r.FullName -replace '\.wav$', '.ref.txt'
    $cel = $motoresR | ForEach-Object { "$((Get-Score $ref (Join-Path $res "$_\$($r.BaseName).txt") -Glossario).wer)%" }
    [void]$md.AppendLine("| $($r.BaseName) | $($cel -join ' | ') |")
  }
}

if ($ditados.Count) {
  $refD = Join-Path $res 'ditados.ref.txt'
  Write-Text $refD (($ditados | ForEach-Object { $_[1] }) -join "`n")
  [void]$md.AppendLine("`n## Ditados`n`n| motor | WER | WER com glossário | termos | tempo (s) |`n|---|---|---|---|---|")
  foreach ($m in $motoresD) {
    $hyp = Join-Path $res "ditados.$m.txt"
    Write-Text $hyp ($hypD[$m] -join "`n")
    $a = Get-Score $refD $hyp
    $b = Get-Score $refD $hyp -Glossario
    [void]$md.AppendLine("| $m | $($a.wer)% | $($b.wer)% | $($b.termos) | $([math]::Round([double]$tempos["ditado-$m"])) |")
  }
}

[void]$md.AppendLine("`nTempo = relógio de parede somado, com a carga do modelo. Cohere na CPU (a CUDA é a E1).")
Write-Text (Join-Path $res 'resumo.md') $md.ToString()
Write-Host ''
Write-Host $md.ToString()
