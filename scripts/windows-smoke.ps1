$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing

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
    $pending = [System.Windows.Automation.PropertyCondition]::new($byName, 'لا توجد أرصدة مخزنية.')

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

    function TapButton([string]$name) {
        ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Button) $name)
    }
    function TapLink([string]$name) {
        ClickElement (NamedControl ([System.Windows.Automation.ControlType]::Hyperlink) $name)
    }
    function Toggle([string]$name) {
        $control = NamedControl ([System.Windows.Automation.ControlType]::CheckBox) $name
        $control.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    }
    function AssertStockState([string]$state) {
        python scripts/windows-stock-assertions.py $state
        if ($LASTEXITCODE -ne 0) { throw "Packaged Windows stock and accounting assertion failed for $state" }
    }
    function CaptureWindow([string]$name) {
        if (-not $env:MK_NATIVE_SCREENSHOT_DIR) { return }
        [void](New-Item -ItemType Directory -Force $env:MK_NATIVE_SCREENSHOT_DIR)
        $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bitmap = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $graphics.CopyFromScreen($screen.X, $screen.Y, 0, 0, $screen.Size)
            $bitmap.Save((Join-Path $env:MK_NATIVE_SCREENSHOT_DIR "$name.png"))
        } finally {
            $graphics.Dispose()
            $bitmap.Dispose()
        }
    }
    function ProductTile([string]$name) {
        $deadline = (Get-Date).AddSeconds(30)
        do {
            $buttons = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $buttonType)
            foreach ($button in $buttons) {
                if ($button.Current.IsEnabled -and $button.Current.Name -like "$name*") { return $button }
            }
            Start-Sleep -Milliseconds 250
        } until ((Get-Date) -ge $deadline)
        throw "The packaged POS did not load $name"
    }
    function AddProduct([string]$name, [string]$price, [int]$kind, [string]$quantity) {
        TapButton 'إضافة منتج'
        TextField 'اسم المنتج' $name
        TextField 'سعر البيع' $price
        if ($kind -gt 0) {
            $type = NamedControl ([System.Windows.Automation.ControlType]::ComboBox) 'نوع المنتج'
            $type.SetFocus()
            [System.Windows.Forms.SendKeys]::SendWait(('{HOME}' + ('{DOWN}' * $kind)))
            TextField 'رصيد افتتاحي' $quantity
        }
        TapButton 'حفظ'
        $resultName = [System.Windows.Automation.PropertyCondition]::new($byName, $name)
        Wait-ForElement $window $resultName "saved $name" | Out-Null
    }

    OpenAccount
    TapLink 'إعدادات الحساب'
    TapLink 'الرئيسية'
    Wait-ForElement $window $homeCondition 'home after leaving account settings' | Out-Null
    OpenAccount
    TapLink 'تغيير كلمة المرور'
    NamedControl ([System.Windows.Automation.ControlType]::Hyperlink) 'الرئيسية' | Out-Null
    TapLink 'العودة إلى الرئيسية'

    TapLink 'المنتجات'
    TapButton 'إضافة تصنيف'
    TextField 'التصنيف' 'Synthetic drinks'
    TapButton 'حفظ'
    NamedControl ([System.Windows.Automation.ControlType]::Button) 'Synthetic drinks' | Out-Null
    AddProduct 'Synthetic coffee' '50' 0 ''
    AddProduct 'Synthetic bottles' '25' 1 '10'
    AddProduct 'Synthetic beans' '800' 2 '2000'
    CaptureWindow 'windows-catalog'
    TapLink 'الطاولات'
    TapLink 'ترابيزة 1'
    ClickElement (ProductTile 'Synthetic coffee')
    ClickElement (ProductTile 'Synthetic bottles')
    ClickElement (ProductTile 'Synthetic bottles')
    ClickElement (ProductTile 'Synthetic beans')
    TapButton '250 جم'
    CaptureWindow 'windows-weight'
    TapButton 'إضافة إلى الطلب'
    TapButton 'حفظ الطلب'
    Wait-ForElement $window $firstTable 'the occupied table' | Out-Null
    TapLink 'المخزون'
    $tracked = [System.Windows.Automation.PropertyCondition]::new($byName, 'Synthetic bottles')
    Wait-ForElement $window $tracked 'reserved inventory' | Out-Null
    AssertStockState 'reserved'
    CaptureWindow 'windows-reservation'
    TapLink 'الطاولات'
    TapLink 'ترابيزة 1'
    NamedControl ([System.Windows.Automation.ControlType]::Button) 'إتمام الدفع' | Out-Null

    OpenAccount
    TapButton 'قفل التطبيق'
    NamedControl ([System.Windows.Automation.ControlType]::Button) 'تبديل الحساب' | Out-Null
    Toggle 'إظهار كلمات المرور'
    TextField 'كلمة المرور' $syntheticPassword
    TapButton 'فتح التطبيق'
    NamedControl ([System.Windows.Automation.ControlType]::Button) 'إتمام الدفع' | Out-Null

    Stop-Process -Id $process.Id
    $process.WaitForExit()
    $process = Start-Process -FilePath $binary.FullName -PassThru
    $deadline = (Get-Date).AddSeconds(45)
    do {
        Start-Sleep -Milliseconds 500
        $process.Refresh()
    } until ($process.MainWindowHandle -ne 0 -or (Get-Date) -ge $deadline)
    if ($process.MainWindowHandle -eq 0) { throw 'Packaged Windows app did not restart' }
    $window = [System.Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
    Toggle 'إظهار كلمات المرور'
    TextField 'اسم المستخدم' 'tester'
    TextField 'كلمة المرور' $syntheticPassword
    TapButton 'تسجيل الدخول'
    TapLink 'الطاولات'
    TapLink 'ترابيزة 1'
    TapButton 'إتمام الدفع'
    TextField 'المبلغ المستلم' '300'
    TapButton 'تأكيد الدفع'
    NamedControl ([System.Windows.Automation.ControlType]::Button) 'طباعة أو حفظ PDF' | Out-Null
    AssertStockState 'paid'
    CaptureWindow 'windows-receipt'
    # Reopen the invoice from history before reversing its financial and inventory effects.
    TapLink 'الفواتير'
    $deadline = (Get-Date).AddSeconds(30)
    $receiptLink = $null
    do {
        foreach ($entry in $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $link)) {
            if ($entry.Current.Name -like '*#1*') { $receiptLink = $entry; break }
        }
        if ($null -eq $receiptLink) { Start-Sleep -Milliseconds 250 }
    } until ($null -ne $receiptLink -or (Get-Date) -ge $deadline)
    if ($null -eq $receiptLink) { throw 'Could not open native invoice history entry' }
    ClickElement $receiptLink
    TapButton 'حذف الفاتورة'
    Toggle 'إرجاع الكميات التالية إلى المخزون'
    TextField 'سبب العملية' 'Synthetic return'
    Toggle 'إظهار كلمات المرور'
    TextField 'كلمة مرور المالك' $syntheticPassword
    Toggle 'إظهار كلمات المرور'
    CaptureWindow 'windows-invoice-deletion'
    TapButton 'تأكيد الإجراء'
    $deleted = [System.Windows.Automation.PropertyCondition]::new($byName, 'محذوفة')
    Wait-ForElement $window $deleted 'deleted receipt' | Out-Null
    AssertStockState 'deleted'
    TapLink 'الفواتير'
    $noMatch = [System.Windows.Automation.PropertyCondition]::new($byName, 'لا توجد فواتير مطابقة.')
    Wait-ForElement $window $noMatch 'empty normal history after deletion' | Out-Null
    TapLink 'الفواتير المحذوفة'
    $archived = $null
    $deadline = (Get-Date).AddSeconds(30)
    do {
        foreach ($entry in $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $link)) {
            if ($entry.Current.Name -like '*#1*') { $archived = $entry; break }
        }
        if ($null -eq $archived) { Start-Sleep -Milliseconds 250 }
    } until ($null -ne $archived -or (Get-Date) -ge $deadline)
    if ($null -eq $archived) { throw 'Could not find the deleted invoice in the Owner archive' }
    TapLink 'الطاولات'
    TapLink 'ترابيزة 1'
    ClickElement (ProductTile 'Synthetic coffee')
    TapButton 'إتمام الدفع'
    TextField 'المبلغ المستلم' '50'
    TapButton 'تأكيد الدفع'
    NamedControl ([System.Windows.Automation.ControlType]::Button) 'طباعة أو حفظ PDF' | Out-Null
    AssertStockState 'next'
    TapLink 'المنتجات'
    TapButton 'إضافة منتج'
    TextField 'اسم المنتج' 'Synthetic linked bottle'
    TextField 'سعر البيع' '25'
    $combo = [System.Windows.Automation.ControlType]::ComboBox
    (NamedControl $combo 'نوع المنتج').SetFocus()
    [System.Windows.Forms.SendKeys]::SendWait('{HOME}{DOWN}')
    (NamedControl $combo 'مصدر المخزون').SetFocus()
    [System.Windows.Forms.SendKeys]::SendWait('{HOME}{DOWN}')
    (NamedControl $combo 'صنف مخزون').SetFocus()
    [System.Windows.Forms.SendKeys]::SendWait('{END}')
    CaptureWindow 'windows-existing-inventory-link'
    TapButton 'حفظ'
    $linked = [System.Windows.Automation.PropertyCondition]::new($byName, 'Synthetic linked bottle')
    Wait-ForElement $window $linked 'linked product saved in the packaged app' | Out-Null
    AssertStockState 'next'
    Write-Output 'Windows packaged POS saved and reopened a mixed order across lock and restart, checked out, and archived a paid invoice'
    Write-Output 'Windows WebView2 rendered and navigated with external proxy traffic blocked'
} finally {
    $process.Refresh()
    if (!$process.HasExited) { Stop-Process -Id $process.Id }
}
