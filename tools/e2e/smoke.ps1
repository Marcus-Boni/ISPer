<#
.SYNOPSIS
  Smoke test do ISPer real: Início, Biblioteca, Configurações e indicador sem erros de JS.
.DESCRIPTION
  Fecha qualquer ISPer aberto, sobe o exe com a porta CDP, confere estado e janelas,
  troca o modo do indicador e volta ao que estava, consulta o atualizador e relança
  o app limpo. Leva ~40 s. Não grava nada.
.EXAMPLE
  .\tools\e2e\smoke.ps1                                   # exe instalado (ou target\release)
  .\tools\e2e\smoke.ps1 -Exe .\target\release\isper-app.exe
#>
param([string]$Exe)
. "$PSScriptRoot\common.ps1"
$exe = Get-IsperExe $Exe
"smoke: $exe"

Stop-Isper
Check (Start-Isper -Exe $exe) "app abriu com a tela Inicio (CDP)"

$st = Invoke-Isper 'home_status'
Check ($st.version -match '^\d+\.\d+\.\d+$') "home_status.version = $($st.version)"
Check ($st.engine.kind -in 'ready', 'loading', 'missing') "motor: $($st.engine.kind)"
Check (-not $st.meeting_active) "sem reuniao ativa"
$errs = Get-JsErrors 'home.html'
Check (@($errs).Count -eq 0) "Inicio sem erros de JS$(Format-JsErrors $errs)"

Invoke-Isper 'open_library_window' '{ meeting: null }' | Out-Null
Wait-IsperWindow 'library.html' | Out-Null
Start-Sleep -Seconds 2
$lib = EvJson 'library.html' 'JSON.stringify({ items: document.querySelectorAll(".item").length, errors: window.__isperErrors || [] })'
Check ($null -ne $lib -and @($lib.errors).Count -eq 0) "Biblioteca abriu sem erros de JS ($($lib.items) reunioes listadas)$(Format-JsErrors $lib.errors)"

Invoke-Isper 'open_settings_window' | Out-Null
Wait-IsperWindow 'settings.html' | Out-Null
Start-Sleep -Seconds 2
$s = Invoke-Isper 'get_settings' 'undefined' 'settings.html'
Check ($s.version -eq $st.version) "Configuracoes: versao $($s.version) (igual ao Inicio)"
$errs = Get-JsErrors 'settings.html'
Check (@($errs).Count -eq 0) "Configuracoes sem erros de JS$(Format-JsErrors $errs)"

# Janela unica (ADR 0020): Inicio, Biblioteca e Configuracoes moram numa
# janela so — pedir uma tela troca a tela, nao abre outra janela.
# @(...) antes do pipe: no PowerShell 5.1 o array do Invoke-RestMethod passaria inteiro, como um item so.
$pages = @(@(Invoke-RestMethod "http://127.0.0.1:$script:CdpPort/json" -TimeoutSec 3) | Where-Object { $_.type -eq 'page' })
Check (-not ($pages | Where-Object { $_.url -match 'home\.html|library\.html|settings\.html' })) "Inicio, Biblioteca e Configuracoes sem janela propria ($($pages.Count) janelas: $(($pages | ForEach-Object { $u = ($_.url -split '/')[-1]; if ($u) { $u } else { 'indicador' } }) -join ', '))"
$sh = EvJson 'app.html' 'JSON.stringify({ view: document.body.dataset.view, frames: [...document.querySelectorAll("iframe.view")].map(f => f.dataset.view), cur: (document.querySelector(".nav-item[aria-current=page]") || {}).dataset?.view || null, errors: window.__isperErrors || [] })'
Check ($sh.view -eq 'settings' -and $sh.cur -eq 'settings') "a janela mostra as Configuracoes e a barra lateral marca o item ($($sh.view))"
Check ((@($sh.frames) -contains 'home') -and (@($sh.frames) -contains 'library')) "as telas visitadas continuam vivas ($(@($sh.frames) -join ', '))"
Check (@($sh.errors).Count -eq 0) "janela principal sem erros de JS$(Format-JsErrors $sh.errors)"
$pal = EvJson 'app.html' '(async () => { document.dispatchEvent(new KeyboardEvent("keydown", { key: "k", code: "KeyK", ctrlKey: true, bubbles: true })); await new Promise(r => setTimeout(r, 250)); const d = document.getElementById("palette"); const open = d.open; const i = document.getElementById("pal-input"); const lib = t("shell.nav.library"); i.value = lib.slice(0, 5).toLowerCase(); i.dispatchEvent(new Event("input")); await new Promise(r => setTimeout(r, 120)); const items = [...document.querySelectorAll(".pal-item .pi-text")].map(e => e.textContent); d.close(); return JSON.stringify({ open, items, lib }); })()'
Check ($null -ne $pal -and $pal.open -and @($pal.items).Count -gt 0 -and $pal.items[0] -like "$($pal.lib)*") "Ctrl+K abre a paleta e a busca acha a Biblioteca, no idioma da tela ('$(@($pal.items)[0])')"
Invoke-Isper 'open_settings_window' "{ section: 'celular' }" | Out-Null
Start-Sleep -Seconds 1
$sec = EvJson 'settings.html' 'JSON.stringify((document.querySelector(".toc a[aria-current=true]") || {}).dataset?.target || null)'
Check ($sec -eq 'celular') "Configuracoes abrem direto na secao pedida ($sec)"

# Recuperacao da Biblioteca (v0.16.1): o botao existe e o comando responde.
# Rodar com a pasta ja indexada devolve 0 novas — idempotente por construcao.
$reimp = EvJson 'settings.html' 'JSON.stringify({ btn: !!document.getElementById("reimport") })'
Check $reimp.btn "Configuracoes tem o botao de reimportar reunioes"
$r = @(Invoke-Isper 'reimport_meetings' 'undefined' 'settings.html')
Check ($r.Count -eq 3 -and $r[0] -eq 0) "reimportar e idempotente (novas=$($r[0]), ja no banco=$($r[1]), falhas=$($r[2]))"

# Campos do passe final (v0.16.0): existem na tela, carregam o valor atual e
# voltam do backend depois de salvar. Sem isto, um id trocado no HTML passa
# despercebido — a tela abre sem erro de JS e simplesmente nao salva nada.
$campos = EvJson 'settings.html' 'JSON.stringify({ spk: !!document.getElementById("speakers"), fin: !!document.getElementById("finalpass"), thr: !!document.getElementById("diarthr"), spkVal: (document.getElementById("speakers")||{}).value, finVal: (document.getElementById("finalpass")||{}).checked })'
Check ($campos.spk -and $campos.fin -and $campos.thr) "Configuracoes tem os campos do passe final (participantes, passe final, limiar)"
Check ($campos.spkVal -eq [string]$s.meeting_speakers -and $campos.finVal -eq ($s.final_pass -ne $false)) "campos do passe final carregados do backend (participantes=$($campos.spkVal), passe final=$($campos.finVal))"

# Pausa do toque e fale: carrega o valor atual, salva 3 s e volta ao que era.
$pausa = { EvJson 'settings.html' 'JSON.stringify({ ok: !!document.getElementById("dictpause"), v: (document.getElementById("dictpause")||{}).value })' }
$p0 = & $pausa
Check ($p0.ok -and $p0.v -eq [string]$s.dictation_pause_ms) "pausa do ditado carregada do backend ($($p0.v) ms)"
Ev 'settings.html' '(() => { document.getElementById("dictpause").value = "3000"; document.getElementById("save").click(); return "ok"; })()' | Out-Null
Start-Sleep -Seconds 2
Check ((Invoke-Isper 'get_settings' 'undefined' 'settings.html').dictation_pause_ms -eq 3000) "Salvar guarda a pausa de 3 s"
Ev 'settings.html' "(() => { document.getElementById('dictpause').value = '$($p0.v)'; document.getElementById('save').click(); return 'ok'; })()" | Out-Null
Start-Sleep -Seconds 2
Check ((Invoke-Isper 'get_settings' 'undefined' 'settings.html').dictation_pause_ms -eq [int]$p0.v) "pausa do ditado de volta a $($p0.v) ms"

# Indicador: mostra, troca para legendas, volta ao modo original.
$original = if ($st.overlay_captions) { 'captions' } elseif ((Invoke-Isper 'overlay_prefs').mini) { 'mini' } else { 'normal' }
Invoke-Isper 'show_indicator_cmd' | Out-Null
Start-Sleep -Seconds 1
$ov = EvJson 'http://tauri.localhost/' 'JSON.stringify({ w: innerWidth, h: innerHeight, cls: document.body.className })'
Check ($ov.w -gt 0) "indicador visivel ($($ov.w)x$($ov.h), modo '$($ov.cls)' -> original '$original')"
Invoke-Isper 'overlay_set_mode' '{ mode: "captions" }' | Out-Null
Start-Sleep -Seconds 1
Check ((EvJson 'http://tauri.localhost/' 'JSON.stringify({ cls: document.body.className })').cls -eq 'captions') "modo legendas (760 px)"
Invoke-Isper 'overlay_set_mode' "{ mode: `"$original`" }" | Out-Null
Start-Sleep -Seconds 1
$back = (EvJson 'http://tauri.localhost/' 'JSON.stringify({ cls: document.body.className })').cls
Check (($original -eq 'normal' -and $back -eq '') -or $back -eq $original) "indicador de volta ao modo original"

# Novidades de 10/09: deteccao de chamada, insights e busca semantica respondem;
# o indicador alterna mostrar/ocultar e o estado original e restaurado ao fim.
Check (($st.PSObject.Properties.Name -contains 'call_detect') -and ($null -ne $st.insights)) "home_status traz call_detect='$($st.call_detect)' e insights (enabled=$($st.insights.enabled), configured=$($st.insights.configured))"
$emb = Invoke-Isper 'embeddings_status'
Check (($null -ne $emb) -and ($emb.PSObject.Properties.Name -contains 'configured')) "busca semantica responde (configured=$($emb.configured), provider='$($emb.provider)')"
$wasPinned = [bool]$st.overlay_pinned
$t1 = Invoke-Isper 'overlay_toggle_pin'
Start-Sleep -Milliseconds 800
Check ((Invoke-Isper 'home_status').overlay_visible -eq $t1) "indicador alternado pelo botao do Inicio (visivel=$t1)"
$t2 = Invoke-Isper 'overlay_toggle_pin'
Start-Sleep -Milliseconds 800
Check (((Invoke-Isper 'home_status').overlay_visible -eq $t2) -and ($t2 -ne $t1)) "indicador alternado de volta (visivel=$t2)"
if ($wasPinned) { Invoke-Isper 'show_indicator_cmd' | Out-Null } else { Invoke-Isper 'overlay_hide' | Out-Null }
Start-Sleep -Milliseconds 500
Check ([bool](Invoke-Isper 'home_status').overlay_pinned -eq $wasPinned) "preferencia do indicador restaurada (fixo=$wasPinned)"
$errs = Get-JsErrors 'home.html'
Check (@($errs).Count -eq 0) "Inicio segue sem erros de JS apos as novidades$(Format-JsErrors $errs)"

$upd = Invoke-Isper 'check_update'
$updText = if ($null -eq $upd) { 'na ultima versao' } elseif ($upd.__error) { "erro amigavel: $($upd.__error)" } else { "versao nova $($upd.version)" }
Check ($null -eq $upd -or $upd.__error -or $upd.version) "atualizador respondeu ($updText)"

Restart-IsperClean $exe
Check (-not (Test-Cdp)) "relancado sem porta CDP"
Finish-E2E 'smoke'
