"""Presentation for the treadmill controller. No hardware access."""
import sys
from math import cos, radians, sin

from PySide6.QtCore import QPointF, QRectF, QSize, Qt
from PySide6.QtGui import QColor, QFont, QIcon, QPainter, QPen, QPixmap, QPolygonF
from PySide6.QtWidgets import (QComboBox, QDialog, QDialogButtonBox, QDoubleSpinBox, QFormLayout, QFrame, QHBoxLayout,
                               QLabel, QListWidget, QPushButton, QVBoxLayout, QWidget)

FONT = "Helvetica Neue" if sys.platform == "darwin" else "Noto Sans"
MINT = "#60efc1"
GOLD = "#ffca78"
MUTED = "#a3b2c6"
INK = "#0e141e"


class Dial(QWidget):
    """The arc is measured speed. The amber mark is the requested speed."""
    maximum = 6.0

    def __init__(self):
        super().__init__()
        self.setMinimumHeight(208)
        self.speed = self.target = None

    def display(self, speed, target):
        if (speed, target) == (self.speed, self.target):
            return
        self.speed, self.target = speed, target
        value = "unknown" if speed is None else f"{speed:.1f} km/h"
        self.setAccessibleName(f"Belt speed {value}")
        self.update()

    def paintEvent(self, event):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        p.translate(self.width() / 2, self.height() / 2)
        scale = min(self.width() / 330, self.height() / 208)
        p.scale(scale, scale)
        p.translate(0, 32)

        def point(value, radius):
            angle = radians(210 - 240 * value / self.maximum)
            return QPointF(radius * cos(angle), -radius * sin(angle))

        for value, color in [(self.maximum, "#293649"), (self.speed, MINT)]:
            if value:
                p.setPen(QPen(QColor(color), 11, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
                sweep = min(value / self.maximum, 1) * 240
                p.drawArc(QRectF(-128, -128, 256, 256), 210 * 16, -round(sweep * 16))
        for i in range(31):
            major = i % 5 == 0
            p.setPen(QPen(QColor(MUTED if major else "#52637a"), 2 if major else 1))
            p.drawLine(point(i / 5, 114), point(i / 5, 104 if major else 109))
        if self.target is not None:
            p.setPen(QPen(QColor(INK), 3))
            p.setBrush(QColor(GOLD))
            p.drawEllipse(point(self.target, 128), 9, 9)

        def caption(text, y, size, color, x=0):
            font = QFont(FONT)
            font.setPixelSize(size)
            font.setWeight(QFont.Weight.Bold if size > 20 else QFont.Weight.DemiBold)
            p.setFont(font)
            p.setPen(QColor(color))
            p.drawText(QRectF(x - 100, y - size, 200, size * 2), Qt.AlignmentFlag.AlignCenter, text)

        caption("—" if self.speed is None else f"{self.speed:.1f}", -15, 72, "#f5f8ff")
        caption("km/h", 34, 16, MUTED)
        caption("0", 44, 13, MUTED, -76)
        caption(f"{self.maximum:g}", 44, 13, MUTED, 76)


def icon(kind, color):
    pix = QPixmap(48, 48)
    pix.fill(Qt.GlobalColor.transparent)
    p = QPainter(pix)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.scale(2, 2)
    p.setBrush(QColor(color))
    p.setPen(Qt.PenStyle.NoPen)
    if kind == "stop":
        p.drawRoundedRect(3, 3, 18, 18, 3, 3)
    elif kind == "start":
        p.drawPolygon(QPolygonF([QPointF(5, 2), QPointF(21, 12), QPointF(5, 22)]))
    else:
        p.setPen(QPen(QColor(color), 4, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
        for x, y in [(2, 14), (9, 9), (16, 4)]:
            p.drawLine(x, 20, x + 5, y)
    p.end()
    return QIcon(pix)


def label(text="", style=""):
    widget = QLabel(text)
    widget.setTextFormat(Qt.TextFormat.PlainText)
    widget.setStyleSheet(style)
    return widget


class SpeedDialog(QDialog):
    """Asks for the two speeds and the treadmill. Not modal, so Stop stays reachable while it is open."""

    def __init__(self, parent, slow, fast, lowest, highest, device, seen, can_switch):
        super().__init__(parent)
        self.setWindowTitle("Settings")
        self.setStyleSheet("""
            QDialog { background: #0e141e; }
            QDoubleSpinBox, QComboBox { background: #192331; border: 1px solid #293649; border-radius: 8px;
                                        padding: 6px 8px; min-width: 110px; }
            QDoubleSpinBox:focus, QComboBox:focus { border-color: #60efc1; }
            QComboBox:disabled { color: #61728a; }
            QComboBox QAbstractItemView { background: #192331; selection-background-color: #293649; }
            QPushButton { font-size: 14px; border-radius: 10px; padding: 8px 18px; }
            QPushButton[text="Cancel"], #scan { background: transparent; color: #a3b2c6; border: 1px solid #293649; }
            QPushButton[text="Cancel"]:hover, #scan:hover { background: #192331; color: #f5f8ff; }
            QPushButton[text="Cancel"]:focus, #scan:focus { border-color: white; }
            #scan:disabled { color: #61728a; }
        """)
        form = QFormLayout(self)
        form.setContentsMargins(22, 20, 22, 20)
        form.setSpacing(12)

        def box(value):
            spin = QDoubleSpinBox(decimals=1, singleStep=0.1, minimum=lowest, maximum=highest, suffix=" km/h")
            spin.setValue(value)
            return spin

        # Editable: a treadmill that is not advertising right now can still be typed in.
        self.name = QComboBox(editable=True, enabled=can_switch)
        self.name.addItems(sorted((set(seen) | {device}) - {''}))
        self.name.setCurrentText(device)
        self.name.setAccessibleName("Treadmill")
        self.scan = QPushButton("Scan", enabled=can_switch)
        self.scan.setObjectName("scan")
        self.scan.setAutoDefault(False)  # Enter in the name box saves, it does not scan
        self.scan.clicked.connect(lambda: (self.scan.setEnabled(False), self.scan.setText("Scanning…")))
        row = QHBoxLayout()
        row.addWidget(self.name, 1)
        row.addWidget(self.scan)
        form.addRow("Treadmill", row)
        self.scan_error = label("", f"color: {GOLD}; font-size: 13px")
        self.scan_error.setWordWrap(True)
        self.scan_error.hide()
        self.scan.clicked.connect(self.scan_error.hide)
        form.addRow(self.scan_error)
        if not can_switch:
            form.addRow(label("Stop the belt to switch treadmill.", f"color: {MUTED}; font-size: 13px"))
        self.original = device
        self.slow, self.fast = box(slow), box(fast)
        # The slow speed can never be set above the fast one.
        self.slow.setMaximum(self.fast.value())
        self.fast.setMinimum(self.slow.value())
        self.slow.valueChanged.connect(self.fast.setMinimum)
        self.fast.valueChanged.connect(self.slow.setMaximum)
        form.addRow("A thread is waiting for you", self.slow)
        form.addRow("All threads are running", self.fast)
        form.addRow(label(f"The treadmill accepts {lowest:g} to {highest:g} km/h.", f"color: {MUTED}; font-size: 13px"))
        buttons = QDialogButtonBox(QDialogButtonBox.StandardButton.Save | QDialogButtonBox.StandardButton.Cancel)
        for button in buttons.buttons():
            button.setIcon(QIcon())  # no desktop-theme icons
        buttons.accepted.connect(self.accept)
        buttons.rejected.connect(self.reject)
        form.addRow(buttons)

    def add_device(self, name):
        if self.name.findText(name) < 0:
            typed = self.name.currentText()  # the first item added would replace it
            self.name.addItem(name)
            self.name.setCurrentText(typed)

    def scan_done(self):
        self.scan.setEnabled(True)
        self.scan.setText("Scan")

    def device(self):
        return self.name.currentText().strip() or self.original

    def speeds(self):
        return round(self.slow.value(), 1), round(self.fast.value(), 1)


class Dashboard(QWidget):
    def __init__(self, device):
        super().__init__()
        self.setWindowIcon(icon("pace", MINT))
        self.setObjectName("dashboard")
        self.setStyleSheet("""
            QWidget { color: #f5f8ff; font: 14px "%s"; }
            #dashboard { background: #0e141e; }
            #threads { background: #192331; border-radius: 16px; }
            QListWidget { background: transparent; border: 0; color: #bac8db; }
            QListWidget::item { padding: 3px 0; }
            QScrollBar:vertical { width: 7px; background: transparent; }
            QScrollBar::handle:vertical { background: #61728a; border-radius: 3px; min-height: 16px; }
            QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical { height: 0; }
            QScrollBar::add-page:vertical, QScrollBar::sub-page:vertical { background: transparent; }
            QPushButton { background: #60efc1; color: #0e141e; border-radius: 16px;
                          font-size: 26px; font-weight: bold; border: 3px solid transparent; }
            QPushButton:hover { background: #89ffda; }
            QPushButton:pressed { background: #3bcda2; }
            QPushButton[stop="true"] { background: #ff746f; }
            QPushButton[stop="true"]:hover { background: #ff918c; }
            QPushButton[stop="true"]:pressed { background: #ed5855; }
            QPushButton:disabled { background: #263345; color: #b1bfd0; }
            QPushButton:focus { border-color: white; }
            #settings { background: transparent; color: #a3b2c6; font-size: 13px; font-weight: normal;
                        border: 1px solid #293649; border-radius: 8px; padding: 3px 10px; }
            #settings:hover { background: #192331; color: #f5f8ff; }
            #settings:focus { border-color: white; }
        """ % FONT)
        self.resize(396, 620)
        self.setMinimumWidth(360)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(22, 18, 22, 22)
        layout.setSpacing(12)
        top = QHBoxLayout()
        logo = label()
        logo.setPixmap(self.windowIcon().pixmap(24, 24))
        top.addWidget(logo)
        top.addWidget(label("Tr3admill", "font-size: 21px; font-weight: bold"))
        top.addStretch()
        self.device_label = label("", f"color: {MUTED}; font-size: 13px")
        top.addWidget(self.device_label)
        self.show_device(device)
        self.settings = QPushButton("Settings")
        self.settings.setObjectName("settings")
        top.addWidget(self.settings)
        layout.addLayout(top)
        self.dial = Dial()
        layout.addWidget(self.dial, 1)
        self.belt = label()
        self.belt.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.belt.setFixedHeight(44)
        self.belt.setWordWrap(True)
        self.belt.setMinimumWidth(0)
        layout.addWidget(self.belt)
        self.stats = label("", "font-size: 17px; font-weight: 600")
        self.stats.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.stats.setFixedHeight(24)
        layout.addWidget(self.stats)
        self.button = QPushButton()
        self.button.setFixedHeight(86)
        self.button.setIconSize(QSize(24, 24))
        self.icons = {key: icon(key, INK) for key in ("start", "stop")}
        layout.addWidget(self.button)

        panel = QFrame()
        panel.setObjectName("threads")
        box = QVBoxLayout(panel)
        box.setContentsMargins(16, 12, 16, 12)
        box.setSpacing(4)
        row = QHBoxLayout()
        row.addWidget(label("T3 Code", "font-weight: bold; font-size: 16px"))
        row.addStretch()
        self.goal = label("", f"color: {GOLD}; font-weight: bold")
        row.addWidget(self.goal)
        box.addLayout(row)
        self.t3 = label("Checking threads…", f"color: {MUTED}")
        box.addWidget(self.t3)
        self.details = QListWidget()
        self.details.setAccessibleName("T3 Code details")
        self.details.setFixedHeight(55)
        self.details.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        self.details.setSelectionMode(QListWidget.SelectionMode.NoSelection)
        box.addWidget(self.details)
        layout.addWidget(panel)
        self.show_status("Looking for treadmill…", MUTED)

    def show_device(self, name):
        self.setWindowTitle(f"Tr3admill · {name}" if name else "Tr3admill")
        self.device_label.setText(name)

    def show_status(self, message, color=MUTED):
        if self.belt.toolTip() == message:
            return
        self.belt.setToolTip(message)
        self.belt.setStyleSheet(f"color: {color}; font-size: 15px; font-weight: 600")
        self.belt.setText(message if len(message) <= 68 else message[:65] + "…")

    def show_action(self, moving, enabled):
        action = "stop" if moving else "start"
        if self.button.text() != action.capitalize():
            self.button.setText(action.capitalize())
            self.button.setIcon(self.icons[action])
            self.button.setProperty("stop", moving)
            self.button.style().unpolish(self.button)
            self.button.style().polish(self.button)
        self.button.setEnabled(enabled)

    def show_threads(self, summary, lines):
        self.t3.setText(summary)
        if lines == [self.details.item(i).text() for i in range(self.details.count())]:
            return
        self.details.clear()
        self.details.addItems(lines)
        for i, line in enumerate(lines):
            self.details.item(i).setToolTip(line)
