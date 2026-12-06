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
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--force-renderer-accessibility --proxy-server=http://127.0.0.1:9 --proxy-bypass-list=<-loopback> --disable-background-networking'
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
    function NamedControl($type, [string]$name) {
        $nameCondition = [System.Windows.Automation.PropertyCondition]::new($byName, $name)
        $typeCondition = [System.Windows.Automation.PropertyCondition]::new($byType, $type)
        Wait-ForElement $window ([System.Windows.Automation.AndCondition]::new($nameCondition, $typeCondition)) $name
    }

    function ClickElement($element) {
        $element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    }

    function TextField([string]$name, [string]$value) {
        $field = NamedControl ([System.Windows.Automation.ControlType]::Edit) $name
        $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($value)
    }

    function OpenAccount {
        $profileName = [System.Windows.Automation.PropertyCondition]::new($byName, 'الحساب')
        $profile = Wait-ForElement $window $profileName 'account menu'
        $pattern = $null
        if ($profile.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern)) {
            $pattern.Expand()
        } else {
            ClickElement $profile
        }
    }

    OpenAccount
    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Hyperlink) 'تغيير كلمة المرور')
    NamedControl ([System.Windows.Automation.ControlType]::Hyperlink) 'الرئيسية' | Out-Null
    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Hyperlink) 'العودة إلى الرئيسية')
    Wait-ForElement $window $homeCondition 'home after leaving account settings' | Out-Null
    OpenAccount
    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Button) 'قفل التطبيق')
    NamedControl ([System.Windows.Automation.ControlType]::Button) 'تبديل الحساب' | Out-Null
    $show = Wait-ForElement $window $checkboxType 'unlock password visibility control'
    $show.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    TextField 'كلمة المرور' $syntheticPassword
    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Button) 'فتح التطبيق')
    Wait-ForElement $window $homeCondition 'home after unlock' | Out-Null

    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Hyperlink) 'المنتجات')
    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Button) 'إضافة تصنيف')
    TextField 'التصنيف' 'Synthetic drinks'
    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Button) 'حفظ')
    NamedControl ([System.Windows.Automation.ControlType]::Button) 'Synthetic drinks' | Out-Null

    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Button) 'إضافة منتج')
    TextField 'اسم المنتج' 'Synthetic coffee'
    TextField 'سعر البيع' '50'
    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Button) 'حفظ')
    NamedControl ([System.Windows.Automation.ControlType]::Button) 'تعديل' | Out-Null

    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Hyperlink) 'نقطة البيع')
    $deadline = (Get-Date).AddSeconds(30)
    $tile = $null
    do {
        $buttons = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $buttonType)
        foreach ($button in $buttons) {
            if ($button.Current.Name -like 'Synthetic coffee*') {
                $tile = $button
                break
            }
        }
        if ($null -eq $tile) { Start-Sleep -Milliseconds 250 }
    } until ($null -ne $tile -or (Get-Date) -ge $deadline)
    if ($null -eq $tile) { throw 'The packaged POS did not load the synthetic product' }
    ClickElement $tile
    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Button) 'إتمام الدفع')
    TextField 'المبلغ المستلم' '100'
    ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Button) 'تأكيد الدفع')
    NamedControl ([System.Windows.Automation.ControlType]::Button) 'طباعة أو حفظ PDF' | Out-Null
    Write-Output 'Windows packaged POS created a product, completed payment, and opened a receipt'
    Write-Output 'Windows WebView2 rendered and navigated with external proxy traffic blocked'
} finally {
    $process.Refresh()
    if (!$process.HasExited) { Stop-Process -Id $process.Id }
}
