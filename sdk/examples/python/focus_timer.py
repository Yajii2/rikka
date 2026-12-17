import sys
import time

import rikka

MANIFEST = """
id = "org.rikka.examples.focus_timer"
name = { default = "Focus Timer", ja = "集中タイマー" }
summary = { default = "Count down a focus session", ja = "集中する時間を計る" }
icon = "timer"
color = "#c2410c"
categories = ["Utility"]

[[settings]]
key = "minutes"
default = 25
summary = { default = "Length of a session in minutes", ja = "1 回の長さ (分)" }
minimum = 1
maximum = 120

[[actions]]
id = "start"
name = { default = "Start a session", ja = "集中を始める" }
icon = "play_arrow"
"""

ENGLISH = """
title = "Focus Timer"
start = "Start"
pause = "Pause"
reset = "Reset"
length = "{minutes, plural, one {# minute} other {# minutes}}"
finished = "Finished at {when, time, short}"
reason = "A focus session is running"
"""

JAPANESE = """
title = "集中タイマー"
start = "開始"
pause = "一時停止"
reset = "リセット"
length = "{minutes, plural, other {# 分}}"
finished = "{when, time, short} に終了"
reason = "集中タイマーが動いています"
"""

MINUTES = "minutes"
TICK = "tick"
TICK_MILLISECONDS = 250
SHORTEST = 1
LONGEST = 120


class Timer:
    """A focus session: counting down while it runs, keeping the display awake."""

    def __init__(self, settings: rikka.Settings) -> None:
        self.settings = settings
        self.deadline: float | None = None
        self.remaining = self.length()
        self.finished_at: int | None = None
        self.wake: rikka.WakeLock | None = None
        self.start_when_shown = False

    def length(self) -> float:
        return self.settings.get_int(MINUTES) * 60.0

    def left(self) -> float:
        if self.deadline is None:
            return self.remaining
        return max(0.0, self.deadline - time.monotonic())

    @property
    def running(self) -> bool:
        return self.deadline is not None

    def start(self, context: rikka.Context) -> None:
        if self.running:
            return
        self.deadline = time.monotonic() + self.remaining
        self.finished_at = None
        self.wake = rikka.WakeLock(rikka.WakeKind.DISPLAY, rikka.tr("reason"))
        context.every(TICK, TICK_MILLISECONDS, self.tick)

    def pause(self, context: rikka.Context) -> None:
        self.remaining = self.left()
        self.deadline = None
        self.wake = None
        context.cancel(TICK)

    def toggle(self, context: rikka.Context) -> None:
        if self.running:
            self.pause(context)
        else:
            self.start(context)

    def tick(self, context: rikka.Context) -> None:
        if self.left() > 0:
            return
        self.pause(context)
        self.remaining = self.length()
        self.finished_at = int(time.time() * 1000)

    def reset(self, context: rikka.Context) -> None:
        self.remaining = self.length()

    def change_length(self, minutes: int) -> None:
        try:
            self.settings.set_int(MINUTES, minutes)
        except rikka.Error:
            return
        if not self.running:
            self.remaining = self.length()

    def setting_changed(self, key: str) -> None:
        if key == MINUTES and not self.running:
            self.remaining = self.length()

    def view(self, view: rikka.View) -> None:
        minutes = self.settings.get_int(MINUTES)
        adjustable = not self.running and not self.settings.is_locked(MINUTES)
        with view.column().gap(rikka.SPACE_ROOMY).padding(rikka.SPACE_LOOSE):
            left = int(self.left() * 1000)
            view.text(rikka.format_duration(left, rikka.DurationStyle.DIGITAL)).text_style(
                rikka.TextRole.DISPLAY
            )
            with view.row().gap(rikka.SPACE_SNUG):
                view.button(rikka.tr("pause" if self.running else "start")).on_press(self.toggle)
                view.button(rikka.tr("reset")).button_style(rikka.ButtonVariant.SECONDARY).enabled(
                    not self.running and self.remaining != self.length()
                ).on_press(self.reset)
            with view.row().gap(rikka.SPACE_SNUG).align_items(rikka.Align.CENTER):
                view.button("−").button_style(rikka.ButtonVariant.SECONDARY).enabled(
                    adjustable and minutes > SHORTEST
                ).on_press(lambda context: self.change_length(minutes - 1))
                view.text(rikka.tr_with("length", rikka.MessageArgs(int=("minutes", minutes))))
                view.button("+").button_style(rikka.ButtonVariant.SECONDARY).enabled(
                    adjustable and minutes < LONGEST
                ).on_press(lambda context: self.change_length(minutes + 1))
            if self.finished_at is not None:
                finished = rikka.MessageArgs(int=("when", self.finished_at))
                view.text(rikka.tr_with("finished", finished)).text_style(rikka.TextRole.CAPTION)

    def shown(self, context: rikka.Context) -> None:
        if self.start_when_shown:
            self.start_when_shown = False
            self.start(context)

    def activate(self, app: rikka.RunningApp, activation: rikka.Activation) -> None:
        """Starts a session when the person picks the Start action, and brings the window
        forward when the timer is started again."""
        wanted = activation.action == "start"
        if app.window_count == 0:
            self.start_when_shown = wanted
            return
        window = app.window(0)
        window.present()
        if wanted and window.post(self.start) is not rikka.Status.OK:
            self.start_when_shown = True


def main() -> int:
    app = rikka.App.from_manifest(MANIFEST)
    app.add_catalog("en.toml", ENGLISH)
    app.add_catalog("ja.toml", JAPANESE)
    timer = Timer(app.settings)
    app.settings.on_change(timer.setting_changed)
    window = rikka.WindowBuilder(timer.view, title=rikka.tr("title"), size=(360, 280))
    window.on_start(timer.shown)
    app.add_window(window)
    app.on_activate(timer.activate)
    try:
        app.run()
    except rikka.Error as error:
        print(f"focus_timer: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
