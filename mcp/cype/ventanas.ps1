# Lista, sin traerlas al frente, las ventanas de un proceso y sus controles con texto.
# Uso: .\ventanas.ps1 -Titulo 'CYPE 3D'  [-Todo]
param([string]$Titulo = 'CYPE', [switch]$Todo)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$raiz = [System.Windows.Automation.AutomationElement]::RootElement
$procesos = Get-Process | Where-Object { $_.MainWindowTitle -match $Titulo }
foreach ($p in $procesos) {
    $cond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $p.Id)
    foreach ($v in $raiz.FindAll([System.Windows.Automation.TreeScope]::Children, $cond)) {
        $r = $v.Current.BoundingRectangle
        "== '$($v.Current.Name)' clase=$($v.Current.ClassName) hwnd=$($v.Current.NativeWindowHandle) pid=$($p.Id) rect=$([int]$r.X),$([int]$r.Y),$([int]$r.Width),$([int]$r.Height)"
        $hijos = $v.FindAll([System.Windows.Automation.TreeScope]::Descendants,
            [System.Windows.Automation.Condition]::TrueCondition)
        foreach ($e in $hijos) {
            $n = $e.Current.Name
            if (-not $Todo -and [string]::IsNullOrWhiteSpace($n)) { continue }
            $q = $e.Current.BoundingRectangle
            "  [$($e.Current.ClassName)] '$n' hwnd=$($e.Current.NativeWindowHandle) en=$($e.Current.IsEnabled) rect=$([int]$q.X),$([int]$q.Y),$([int]$q.Width),$([int]$q.Height)"
        }
    }
}
