# AutoRebar MCP - lee y rellena un formulario de AutoRebar por accesibilidad (UI Automation).
# No trae la ventana al frente ni mueve el raton: usa los patrones Value, Toggle,
# SelectionItem e Invoke sobre los controles, localizados por su AutomationId.
#
#   -Poner  "id=valor<US>id=valor"   (separador: caracter 0x1F)
#   -Pulsar idBoton                  (se prueba tambien con la inicial cambiada: ButtonOk / buttonOk)
#   -Volcar                          lista los controles con su valor
# Codigos de salida: 0 bien, 2 no hay formulario, 3 no existe el control pedido.
param([int]$IdProceso, [string]$Titulo = '.', [string]$Poner = '', [string]$Pulsar = '', [switch]$Volcar)
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$AE = [System.Windows.Automation.AutomationElement]; $TS = [System.Windows.Automation.TreeScope]
$todo = [System.Windows.Automation.Condition]::TrueCondition
$form = $null
foreach ($w in $AE::RootElement.FindAll($TS::Children, $todo)) {
    if ($w.Current.ProcessId -ne $IdProceso) { continue }
    if ($w.Current.ClassName -match 'WindowsForms|#32770' -and $w.Current.Name -match $Titulo) { $form = $w; break }
    foreach ($k in $w.FindAll($TS::Children, $todo)) {
        if ($k.Current.ClassName -match 'WindowsForms|#32770' -and $k.Current.Name -match $Titulo) { $form = $k; break }
    }
    if ($form) { break }
}
if (-not $form) { "SIN_FORMULARIO $Titulo"; exit 2 }
"FORMULARIO`t" + $form.Current.Name.Replace("`r`n", ' ') + "`t" + $form.Current.AutomationId

function Buscar($id) {
    # Una pestana activa tiene dos elementos con el mismo id (la pestana y su pagina):
    # se prefiere el TabItem, que es el que se puede seleccionar.
    foreach ($n in @($id, ($id.Substring(0, 1).ToUpper() + $id.Substring(1)), ($id.Substring(0, 1).ToLower() + $id.Substring(1)))) {
        $els = $form.FindAll($TS::Descendants, (New-Object System.Windows.Automation.PropertyCondition($AE::AutomationIdProperty, $n)))
        if ($els.Count -eq 0) { continue }
        foreach ($e in $els) { if ($e.Current.ControlType -eq [System.Windows.Automation.ControlType]::TabItem) { return $e } }
        return $els[0]
    }
    return $null
}
function Valor($el) {
    $v = ''
    try { $v = $el.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value } catch {}
    try { $v = [string]$el.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState } catch {}
    try { if ($el.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected) { $v = 'Seleccionado' } } catch {}
    return $v
}
$falta = $false
if ($Poner) {
    foreach ($par in $Poner.Split([char]0x1F)) {
        $i = $par.IndexOf('='); $id = $par.Substring(0, $i); $v = $par.Substring($i + 1)
        $el = Buscar $id
        if (-not $el) { "NO_EXISTE`t$id"; $falta = $true; continue }
        if (-not $el.Current.IsEnabled) { "INACTIVO`t$id"; $falta = $true; continue }
        $ok = $false
        try { $el.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($v); $ok = $true } catch {}
        if (-not $ok) {
            try {
                $tp = $el.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
                $quiero = if ($v -in '1', 'true', 'True', 'On', 'si') { 'On' } else { 'Off' }
                if ([string]$tp.Current.ToggleState -ne $quiero) { $tp.Toggle() }
                $ok = $true
            } catch {}
        }
        if (-not $ok) {
            try {
                $sp = $el.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern)
                if (-not $sp.Current.IsSelected) { $sp.Select(); Start-Sleep -Milliseconds 300 }
                $ok = $true
            } catch {}
        }
        "PUESTO`t$id`t" + (Valor $el) + "`t$ok"
        if (-not $ok) { $falta = $true }
    }
}
if ($Volcar) {
    foreach ($el in $form.FindAll($TS::Descendants, $todo)) {
        $c = $el.Current
        if (-not $c.AutomationId -or $c.AutomationId -match '^\d+$') { continue }
        $tipo = $c.ControlType.ProgrammaticName.Replace('ControlType.', '')
        if ($tipo -in 'Group', 'Pane', 'Tab', 'Button') { if ($tipo -ne 'Button') { continue } }
        "CONTROL`t$tipo`t" + $c.AutomationId + "`t" + $c.Name.Replace("`r`n", ' ').Replace("`n", ' ') + "`t" + (Valor $el)
    }
}
if ($falta) { exit 3 }
if ($Pulsar) {
    $el = Buscar $Pulsar
    if (-not $el) { "NO_EXISTE`t$Pulsar"; exit 3 }
    $el.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    "PULSADO`t$Pulsar"
}
exit 0
