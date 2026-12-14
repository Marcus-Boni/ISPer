<#
.SYNOPSIS
  Nomes pela voz ponta a ponta (ADR 0031), no ISPer real e sem Teams.
.DESCRIPTION
  Um "Teams" de mentira (o powershell.exe copiado como isper-e2e-voz.exe)
  toca a fixture de uma voz, e a fonte do audio vira process:isper-e2e-voz.exe
  (o mesmo process loopback de "So o Microsoft Teams"). Os nomes do Teams
  ficam desligados: o unico nome que aparece vem da voz.

    A) a opcao nasce desligada; ligada pela tela, nos dois idiomas, com o que
       falta para valer. Uma reuniao guarda a impressao do grupo (o log diz
       quantas, nunca de quem); nomear o grupo faz dela voz conhecida.
    B) a mesma voz de novo: o grupo ganha o nome como sugestao "pela voz", so
       na Biblioteca. A ata e o SRT continuam com "Participante N".
    C) Configuracoes: a voz na lista, desligar pergunta antes de apagar,
       "Esquecer" apaga, e o nome nao aparece nos logs nem no diagnostico.

  Precisa do modelo Whisper e dos modelos de diarizacao. Leva ~4 min.
.EXAMPLE
  .\tools\e2e\voice-names.ps1 -Exe .\target\release\isper-app.exe
#>
param([string]$Exe)
. "$PSScriptRoot\common.ps1"
$exe = Get-IsperExe $Exe
"voice-names: $exe"

$oneVoice = Join-Path (Join-Path $script:E2ERoot 'fixtures') 'fala-16k.wav'
$work = Join-Path ([IO.Path]::GetTempPath()) "isper-e2e-voz-$PID"
New-Item -ItemType Directory -Force $work | Out-Null
$utf8 = New-Object Text.UTF8Encoding $false
# Um nome que nao existe em lugar nenhum: se ele aparecer fora da
# Biblioteca e das Configuracoes, vazou.
$name = 'Vozilda Sintetica'

$fakeName = 'isper-e2e-voz.exe'
$fakeTeams = Join-Path $work $fakeName
Copy-Item (Join-Path $PSHOME 'powershell.exe') $fakeTeams -Force

Stop-Isper
Check (Start-Isper -Exe $exe) "app abriu (CDP)"
$st = Invoke-Isper 'home_status'
$diar = Invoke-Isper 'diarize_status'
Check ($st.engine.kind -eq 'ready' -and $diar -eq $true) "motor pronto e modelos de diarizacao instalados"
if ($st.engine.kind -ne 'ready' -or $diar -ne $true) { "sem modelo Whisper ou de diarizacao: abortando"; Stop-Isper; Finish-E2E 'voice-names' }

# ---- A) a opcao, nos dois idiomas, e o que falta para ela valer.
Invoke-Isper 'open_settings_window' | Out-Null
Check (Wait-IsperWindow 'settings.html') "Configuracoes abriram"
$s0 = Invoke-Isper 'get_settings' 'undefined' 'settings.html'
Check ($s0 -and $s0.voice_names -eq $false) "a opcao nasce desligada"
$origLang = $s0.ui_lang
$view = { EvJson 'settings.html' 'JSON.stringify({ text: document.querySelector("[data-i18n=\"settings.reunioes.voice-names\"]").textContent, req: document.getElementById("voicenamesreq").textContent, reqHidden: document.getElementById("voicenamesreq").hidden, box: !document.getElementById("voicebox").hidden, rows: [...document.querySelectorAll("#voicelist [role=listitem]")].map(r => r.textContent), empty: !document.getElementById("voiceempty").hidden, off: !document.getElementById("voiceoff").hidden, offText: document.getElementById("voiceofftext").textContent, on: document.getElementById("voicenames").checked, errors: window.__isperErrors || [] })' }
Invoke-Isper 'set_ui_lang' "{ lang: 'en' }" 'settings.html' | Out-Null
Start-Sleep -Milliseconds 800
$en = & $view
Check ($en -and $en.text -like 'Recognize known voices*') "rotulo em ingles ('$($en.text)')"
Invoke-Isper 'set_ui_lang' "{ lang: 'pt-BR' }" 'settings.html' | Out-Null
Start-Sleep -Milliseconds 800
$pt = & $view
Check ($pt -and $pt.text -like 'Reconhecer vozes conhecidas*') "rotulo em pt-BR ('$($pt.text)')"
Check ($pt -and $pt.reqHidden -and -not $pt.box) "desligada, nem o que falta nem a lista aparecem"

# Liga sem o passe final: a tela diz o que falta.
Ev 'settings.html' '(() => { const f = document.getElementById("finalpass"); f.checked = false; f.dispatchEvent(new Event("change")); const c = document.getElementById("voicenames"); c.checked = true; c.dispatchEvent(new Event("change")); return "ok"; })()' | Out-Null
$miss = & $view
Check ($miss -and -not $miss.reqHidden -and $miss.req -notlike 'Pronto*') "pre-requisito que falta aparece ('$($miss.req)')"
Check ($miss -and $miss.box -and $miss.empty) "ligada, a lista aparece vazia"
Ev 'settings.html' '(() => { const f = document.getElementById("finalpass"); f.checked = true; f.dispatchEvent(new Event("change")); document.getElementById("save").click(); return "ok"; })()' | Out-Null
Start-Sleep -Seconds 2
$ready = & $view
Check ($ready -and $ready.req -like 'Pronto*') "com o passe final, a tela diz que esta pronto ('$($ready.req)')"
Check ((Invoke-Isper 'get_settings' 'undefined' 'settings.html').voice_names -eq $true) "Salvar liga a opcao"
Check ((Get-Content (Get-E2EDataPath 'config.toml') -Raw) -match 'voice_names = true') "config.toml guarda voice_names = true"
Check (@($ready.errors).Count -eq 0) "Configuracoes sem erro de JS $(Format-JsErrors $ready.errors)"

# A fonte de teste: o processo do "Teams" de mentira.
Stop-Isper
$cfgPath = Get-E2EDataPath 'config.toml'
$cfgText = Get-Content $cfgPath -Raw
$cfgText = if ($cfgText -match '(?m)^meeting_source = ') { $cfgText -replace '(?m)^meeting_source = .*$', "meeting_source = `"process:$fakeName`"" } else { "meeting_source = `"process:$fakeName`"`n" + $cfgText }
[IO.File]::WriteAllText($cfgPath, $cfgText, $utf8)
Check (Start-Isper -Exe $exe) "app reabriu com a fonte process:$fakeName"
Check ((Invoke-Isper 'get_settings').meeting_source -eq "process:$fakeName") "a fonte de teste valeu"

function Show-Check { param([bool]$Ok, [string]$What) Check $Ok $What | Write-Host }

function Get-VoiceLog {
  param([int]$Id)
  @(Get-Content (Get-TodayLog) -Encoding UTF8 -ErrorAction SilentlyContinue | Where-Object {
      $_ -match 'nomes pela voz' -and ($_ -match ('"meeting_id":' + $Id + '\b') -or $_ -match ('meeting_id=' + $Id + '\b'))
    }) | Select-Object -Last 1
}

function Test-FinalPassDone {
  param([int]$Id)
  @(Get-Content (Get-TodayLog) -Encoding UTF8 -ErrorAction SilentlyContinue | Where-Object {
      ($_ -match 'final publicada' -or $_ -match 'passe final falhou' -or $_ -match 'durante o passe final') -and
      ($_ -match ('"meeting_id":' + $Id + '\b') -or $_ -match ('meeting_id=' + $Id + '\b'))
    }).Count -gt 0
}

# Uma reuniao com a voz tocando tres vezes (~31 s de fala).
function Invoke-VoiceMeeting {
  param([string]$Tag)
  $before = @(Invoke-Isper 'list_meetings' '{ query: null }')
  $plays = (1..3 | ForEach-Object { "`$p = New-Object Media.SoundPlayer '$oneVoice'; `$p.PlaySync(); Start-Sleep -Milliseconds 1500" }) -join '; '
  $proc = Start-Process $fakeTeams -ArgumentList @('-NoProfile', '-NonInteractive', '-Command', "Start-Sleep -Seconds 4; $plays; Start-Sleep -Seconds 2") -PassThru -WindowStyle Hidden
  Start-Sleep -Milliseconds 800
  $r = Invoke-Isper 'toggle_meeting_cmd'
  Show-Check ($null -eq $r -or -not $r.__error) "[$Tag] reuniao iniciada com a voz tocando"
  $proc.WaitForExit(120000) | Out-Null
  Invoke-Isper 'toggle_meeting_cmd' | Out-Null
  $id = $null
  for ($i = 0; $i -lt 40 -and -not $id; $i++) {
    Start-Sleep -Seconds 1
    $new = @(@(Invoke-Isper 'list_meetings' '{ query: null }') | Where-Object { $before.id -notcontains $_.id })
    if ($new.Count) { $id = $new[0].id }
  }
  Show-Check ([bool]$id) "[$Tag] reuniao salva (id $id)"
  if (-not $id) { return $null }
  $done = $false
  for ($i = 0; $i -lt 300 -and -not $done; $i++) { Start-Sleep -Seconds 1; $done = Test-FinalPassDone $id }
  Show-Check $done "[$Tag] passe final terminou"
  Start-Sleep -Seconds 2
  Invoke-Isper 'get_meeting' "{ id: $id }"
}

$a = Invoke-VoiceMeeting 'A'
$groupsA = @($a.segments | Where-Object { $_.speaker -like 'Participante *' } | ForEach-Object { $_.speaker } | Sort-Object -Unique)
Check ($groupsA.Count -ge 1) "[A] falas como 'Participante N' ($($groupsA -join ', '))"
$logA = Get-VoiceLog $a.meeting.id
Check ($logA -match '"guardadas":\s*[1-9]') "[A] o log diz quantas impressoes foram guardadas ($logA)"
Check ($logA -match '"sugeridas":\s*0') "[A] sem voz conhecida, nenhuma sugestao"
Check (@(Invoke-Isper 'list_known_voices').Count -eq 0) "[A] grupo sem nome nao e voz conhecida"
# Nomear o grupo, como o clique da Biblioteca faz.
$n = Invoke-Isper 'rename_speaker' "{ id: $($a.meeting.id), from: '$($groupsA[0])', to: '$name' }"
Check ($n -gt 0) "[A] '$($groupsA[0])' virou '$name' ($n falas)"
$known = @(Invoke-Isper 'list_known_voices')
Check ($known.Count -eq 1 -and $known[0].name -eq $name -and $known[0].meetings -eq 1) "[A] o nome dado faz da voz uma voz conhecida"

# ---- B) a mesma voz: o nome volta como sugestao pela voz.
$b = Invoke-VoiceMeeting 'B'
$logB = Get-VoiceLog $b.meeting.id
Check ($logB -match '"conhecidas":\s*1' -and $logB -match '"sugeridas":\s*1') "[B] o log diz 1 voz conhecida e 1 sugestao ($logB)"
$byVoice = @($b.segments | Where-Object { $_.detected_by -eq 'voice' })
Check ($byVoice.Count -gt 0 -and @($byVoice | Where-Object { $_.detected_speaker -ne $name }).Count -eq 0) "[B] $($byVoice.Count) falas ganharam '$name' pela voz"
Check (@($byVoice | Where-Object { $_.speaker -notlike 'Participante *' }).Count -eq 0) "[B] por baixo, o rotulo continua 'Participante N'"
Check ((Get-Content $b.meeting.md_path -Raw -Encoding UTF8) -notmatch $name) "[B] a ata (.md) nao tem a sugestao"
$srt = Invoke-Isper 'export_meeting' "{ id: $($b.meeting.id), format: 'srt' }"
Check ((Test-Path $srt) -and ((Get-Content $srt -Raw -Encoding UTF8) -notmatch $name)) "[B] o SRT nao tem a sugestao"

Invoke-Isper 'open_library_window' "{ meeting: $($b.meeting.id) }" | Out-Null
$libJs = 'JSON.stringify({ det: [...document.querySelectorAll("#detail .sp.detected")].map(e => ({ text: e.textContent, title: e.title })), errors: window.__isperErrors || [] })'
$lib = $null
for ($i = 0; $i -lt 10; $i++) {
  Start-Sleep -Seconds 2
  $lib = EvJson 'library.html' $libJs
  if ($lib -and @($lib.det).Count -gt 0) { break }
}
Check ($lib -and @($lib.det).Count -gt 0 -and @($lib.det)[0].text -eq $name) "[B] a Biblioteca mostra '$name' com o sublinhado pontilhado"
Check ($lib -and @($lib.det)[0].title -like 'Sugerido pela voz*') "[B] a dica diz que veio da voz ('$(@($lib.det)[0].title)')"
Check ($lib -and @($lib.errors).Count -eq 0) "[B] Biblioteca sem erro de JS $(Format-JsErrors $lib.errors)"

# ---- C) Configuracoes: a lista, desligar pergunta, Esquecer apaga.
Invoke-Isper 'open_settings_window' | Out-Null
Wait-IsperWindow 'settings.html' | Out-Null
$v = $null
for ($i = 0; $i -lt 10; $i++) {
  Start-Sleep -Seconds 1
  $v = & $view
  if ($v -and @($v.rows).Count -gt 0) { break }
}
Check ($v -and @($v.rows).Count -eq 1 -and @($v.rows)[0] -like "*$name*") "[C] a voz aparece na lista das Configuracoes"
Ev 'settings.html' '(() => { const c = document.getElementById("voicenames"); c.checked = false; c.dispatchEvent(new Event("change")); return "ok"; })()' | Out-Null
$v = & $view
Check ($v -and $v.off -and $v.offText -like 'Desligar apaga*') "[C] desligar com voz guardada pergunta antes ('$($v.offText)')"
Ev 'settings.html' 'document.getElementById("voiceoffno").click(), "ok"' | Out-Null
$v = & $view
Check ($v -and $v.on -and -not $v.off) "[C] Cancelar deixa a opcao ligada"
# Dois cliques: o primeiro arma, o segundo esquece.
Ev 'settings.html' '(() => { const b = document.querySelector("#voicelist button"); if (!b) return "sem botao"; b.click(); b.click(); return "ok"; })()' | Out-Null
Start-Sleep -Seconds 2
$v = & $view
Check (@(Invoke-Isper 'list_known_voices').Count -eq 0 -and $v -and $v.empty) "[C] 'Esquecer' apagou a voz"

$logsLeak = @(Get-ChildItem (Get-E2ELogsDir) -File | Where-Object { (Get-Content $_.FullName -Raw -Encoding UTF8) -match $name })
Check ($logsLeak.Count -eq 0) "nenhum log tem o nome ($($logsLeak.Name -join ', '))"
$zip = Invoke-Isper 'export_diagnostics' 'undefined' 'settings.html'
if ($zip -and -not $zip.__error -and (Test-Path $zip)) {
  $dz = Join-Path $work 'diag'
  Expand-Archive $zip $dz -Force
  $diagLeak = @(Get-ChildItem $dz -Recurse -File | Where-Object { (Get-Content $_.FullName -Raw -Encoding UTF8 -ErrorAction SilentlyContinue) -match $name })
  Check ($diagLeak.Count -eq 0) "o pacote de diagnostico nao tem o nome"
  Remove-Item $zip -Force -ErrorAction SilentlyContinue
} else {
  Check $false "pacote de diagnostico gerado ($($zip.__error))"
}

# Desligar pela tela. (A tela nao conhece a fonte de teste: volta para o sistema.)
Ev 'settings.html' '(() => { const s = document.getElementById("source"); s.value = "system"; const c = document.getElementById("voicenames"); c.checked = false; c.dispatchEvent(new Event("change")); document.getElementById("save").click(); return "ok"; })()' | Out-Null
Start-Sleep -Seconds 2
Check ((Invoke-Isper 'get_settings' 'undefined' 'settings.html').voice_names -eq $false) "desligar pela tela grava a opcao desligada"
if ($origLang) { Invoke-Isper 'set_ui_lang' "{ lang: '$origLang' }" 'settings.html' | Out-Null }

Restart-IsperClean $exe
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
Finish-E2E 'voice-names'
