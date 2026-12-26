import QtQuick
import QtQuick.Templates as T

// Whatever can be pressed. Qt's own only know the space bar; people press Enter as well.
T.AbstractButton {
    Keys.onReturnPressed: click()
    Keys.onEnterPressed: click()
}
