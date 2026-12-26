# Takes a picture of a part of the screen: photograph-desktop.ps1 FILE.png LEFT TOP WIDTH HEIGHT
# Only of a part, because the rest of a desktop is nobody's business.
param(
    [Parameter(Mandatory)][string]$File,
    [Parameter(Mandatory)][int]$Left,
    [Parameter(Mandatory)][int]$Top,
    [Parameter(Mandatory)][int]$Width,
    [Parameter(Mandatory)][int]$Height
)
Add-Type -AssemblyName System.Drawing
$picture = New-Object System.Drawing.Bitmap $Width, $Height
[System.Drawing.Graphics]::FromImage($picture).CopyFromScreen($Left, $Top, 0, 0, $picture.Size)
$picture.Save($File)
