$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

function Wait-ForElement {
    param(
        [System.Windows.Automation.AutomationElement] $Root,
        [System.Windows.Automation.Condition] $Condition,
        [string] $Description
    )

    $deadline = (Get-Date).AddSeconds(30)
    do {
        $element = $Root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $Condition)
        if ($null -ne $element) { return $element }
        Start-Sleep -Milliseconds 250
    } until ((Get-Date) -ge $deadline)
    throw "Timed out waiting for $Description in the native accessibility tree"
}

$binary = Get-Item src-tauri/target/release/mk-coffee.exe
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--force-renderer-accessibility --proxy-server=http://127.0.0.1:9 --proxy-bypass-list=<-loopback> --disable-background-networking --remote-debugging-port=9227'
$process = Start-Process -FilePath $binary.FullName -PassThru

try {
    $deadline = (Get-Date).AddSeconds(45)
    do {
        Start-Sleep -Milliseconds 500
        $process.Refresh()
        if ($process.HasExited) { throw "MK COFFEE exited during startup" }
    } until ($process.MainWindowHandle -ne 0 -or (Get-Date) -ge $deadline)
    if ($process.MainWindowHandle -eq 0 -or $process.MainWindowTitle -ne 'MK COFFEE') {
        throw "MK COFFEE did not create its desktop window"
    }
    Write-Output 'Windows native window started'
    $window = [System.Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
    $byName = [System.Windows.Automation.AutomationElement]::NameProperty
    $byType = [System.Windows.Automation.AutomationElement]::ControlTypeProperty
    $homeCondition = [System.Windows.Automation.PropertyCondition]::new($byName, 'الرئيسية')
    $inventoryName = [System.Windows.Automation.PropertyCondition]::new($byName, 'المخزون')
    $link = [System.Windows.Automation.PropertyCondition]::new($byType, [System.Windows.Automation.ControlType]::Hyperlink)
    $inventory = [System.Windows.Automation.AndCondition]::new($inventoryName, $link)
    $pending = [System.Windows.Automation.PropertyCondition]::new($byName, 'هذا القسم لم يُنفّذ بعد.')

    $checkboxType = [System.Windows.Automation.PropertyCondition]::new($byType, [System.Windows.Automation.ControlType]::CheckBox)
    $show = Wait-ForElement $window $checkboxType 'the first-run password visibility control'
    $show.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    $editType = [System.Windows.Automation.PropertyCondition]::new($byType, [System.Windows.Automation.ControlType]::Edit)
    $fields = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $editType)
    if ($fields.Count -ne 4) { throw 'Owner setup did not expose four accessible input fields' }
    $syntheticPassword = [guid]::NewGuid().ToString()
    $values = @('Synthetic Owner', 'tester', $syntheticPassword, $syntheticPassword)
    for ($index = 0; $index -lt $values.Count; $index++) {
        $fields[$index].GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($values[$index])
    }
    $setupName = [System.Windows.Automation.PropertyCondition]::new($byName, 'إنشاء حساب المالك')
    $buttonType = [System.Windows.Automation.PropertyCondition]::new($byType, [System.Windows.Automation.ControlType]::Button)
    $submit = Wait-ForElement $window ([System.Windows.Automation.AndCondition]::new($setupName, $buttonType)) 'the owner setup button'
    $submit.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Wait-ForElement $window $homeCondition 'the Arabic home screen' | Out-Null
    $inventoryLink = Wait-ForElement $window $inventory 'the inventory link'
    $inventoryLink.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Wait-ForElement $window $pending 'the inventory route content' | Out-Null
    $tablesName = [System.Windows.Automation.PropertyCondition]::new($byName, 'الطاولات')
    $tablesLink = Wait-ForElement $window ([System.Windows.Automation.AndCondition]::new($tablesName, $link)) 'the Tables link'
    $tablesLink.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    $firstTable = [System.Windows.Automation.PropertyCondition]::new($byName, 'إجراءات الطاولة — ترابيزة 1')
    Wait-ForElement $window ([System.Windows.Automation.AndCondition]::new($firstTable, $buttonType)) 'the first persisted table' | Out-Null
    node scripts/windows-sale.mjs
    if ($LASTEXITCODE -ne 0) { throw 'Packaged Windows sale failed' }
    Write-Output 'Windows WebView2 rendered and navigated with external proxy traffic blocked'
} finally {
    $process.Refresh()
    if (!$process.HasExited) { Stop-Process -Id $process.Id }
}
