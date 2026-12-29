$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
$f=New-Object Windows.Forms.Form
$f.Text='Rustary  |  Search settings'
$f.ClientSize='680,605'
$f.StartPosition='CenterScreen'
$f.FormBorderStyle='FixedDialog'
$f.MaximizeBox=$false
$f.BackColor='#1b1f26'
$f.ForeColor='WhiteSmoke'
$f.Font=New-Object Drawing.Font('Segoe UI',10)
function control($type,$caption,$x,$y,$w,$h){
 $c=New-Object "Windows.Forms.$type"
 $c.SetBounds($x,$y,$w,$h)
 $c.Text=$caption
 $c.ForeColor='WhiteSmoke'
 if($type -eq 'Button'){$c.FlatStyle='Flat';$c.FlatAppearance.BorderSize=0;$c.BackColor='#334253';$c.Cursor='Hand'}
 if($type -eq 'ListBox'){$c.BackColor='#242c37';$c.BorderStyle='None';$c.HorizontalScrollbar=$true}
 $f.Controls.Add($c)
 return $c
}
$header=control Label 'Search locations' 24 20 410 38
$header.Font=New-Object Drawing.Font('Segoe UI Semibold',16)
$null=control Label 'Include these folders and their subfolders' 24 67 590 26
$inc=control ListBox '' 24 98 510 158
$add=control Button 'Add folder' 548 98 108 36
$remove=control Button 'Remove' 548 142 108 36
$null=control Label 'Exclude folders by path or by name anywhere in the index' 24 274 630 26
$exc=control ListBox '' 24 305 510 195
$skip=control Button 'Add folder' 548 305 108 36
$del=control Button 'Remove' 548 349 108 36
$name=control TextBox '' 24 502 390 30
$name.BackColor='#333c49'
$byname=control Button 'Add name' 424 500 110 30
$reset=control Button 'Restore defaults' 24 553 155 36
$cancel=control Button 'Cancel' 424 553 95 36
$save=control Button 'Save & rescan' 528 553 128 36
$save.Text='Save && rescan'
$save.BackColor='#2662a5'
function loadRules($lines){
 $inc.Items.Clear();$exc.Items.Clear()
 foreach($s in $lines){$s=$s.TrimEnd();if($s.StartsWith('+')){[void]$inc.Items.Add($s.Substring(1))}elseif($s.StartsWith('-')){[void]$exc.Items.Add($s.Substring(1))}}
}
function pick($list){
 $d=New-Object Windows.Forms.FolderBrowserDialog
 if($d.ShowDialog($f) -eq 'OK' -and !$list.Items.Contains($d.SelectedPath)){[void]$list.Items.Add($d.SelectedPath)}
 $d.Dispose()
}
$add.Add_Click({pick $inc})
$skip.Add_Click({pick $exc})
$remove.Add_Click({if($inc.SelectedIndex -ge 0){$inc.Items.RemoveAt($inc.SelectedIndex)}})
$del.Add_Click({if($exc.SelectedIndex -ge 0){$exc.Items.RemoveAt($exc.SelectedIndex)}})
$byname.Add_Click({$v=$name.Text.Trim();if($v -and $v.IndexOfAny([IO.Path]::GetInvalidFileNameChars()) -lt 0 -and !$exc.Items.Contains($v)){[void]$exc.Items.Add($v);$name.Clear()}})
$reset.Add_Click({loadRules ($env:RUSTARY_DEFAULTS -split "`n")})
$cancel.Add_Click({$f.Close()})
$save.Add_Click({
 $lines=@($inc.Items|ForEach-Object {"+"+$_})+@($exc.Items|ForEach-Object {"-"+$_})
 [IO.File]::WriteAllLines($env:RUSTARY_SETTINGS,[string[]]$lines,[Text.UTF8Encoding]::new($false))
 $f.DialogResult='OK';$f.Close()
})
loadRules ($env:RUSTARY_RULES -split "`n")
if($f.ShowDialog() -eq 'OK'){exit 0}
exit 2

