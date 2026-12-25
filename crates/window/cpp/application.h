#pragma once

#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>

// The few things that a Qt program sets at its start and that CXX-Qt has no words for.
inline void
prepareApplication()
{
  // With its window closed, the program goes on: there are the icon next to the clock and the panel.
  QGuiApplication::setQuitOnLastWindowClosed(false);

  QIcon icon;
  for (const auto size : { 16, 32, 48, 256 }) {
    icon.addFile(QStringLiteral(":/locutura/assets/locutura-%1.png").arg(size));
  }
  QGuiApplication::setWindowIcon(icon);
}
