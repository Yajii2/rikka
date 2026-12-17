import os.rikka.Activation;
import os.rikka.Align;
import os.rikka.App;
import os.rikka.ButtonVariant;
import os.rikka.Context;
import os.rikka.DurationStyle;
import os.rikka.MessageArgs;
import os.rikka.Rikka;
import os.rikka.RikkaException;
import os.rikka.RunningApp;
import os.rikka.Settings;
import os.rikka.Status;
import os.rikka.TextRole;
import os.rikka.View;
import os.rikka.WakeKind;
import os.rikka.WakeLock;
import os.rikka.Window;
import os.rikka.WindowBuilder;

/** A focus session: counting down while it runs, keeping the display awake. */
public final class FocusTimer {
    private static final String MANIFEST = """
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
            """;

    private static final String ENGLISH = """
            title = "Focus Timer"
            start = "Start"
            pause = "Pause"
            reset = "Reset"
            length = "{minutes, plural, one {# minute} other {# minutes}}"
            finished = "Finished at {when, time, short}"
            reason = "A focus session is running"
            """;

    private static final String JAPANESE = """
            title = "集中タイマー"
            start = "開始"
            pause = "一時停止"
            reset = "リセット"
            length = "{minutes, plural, other {# 分}}"
            finished = "{when, time, short} に終了"
            reason = "集中タイマーが動いています"
            """;

    private static final String MINUTES = "minutes";
    private static final String TICK = "tick";
    private static final int TICK_MILLISECONDS = 250;
    private static final long SHORTEST = 1;
    private static final long LONGEST = 120;

    private final Settings settings;
    private long deadline;
    private boolean running;
    private long remaining;
    private Long finishedAt;
    private WakeLock wake;
    private boolean startWhenShown;

    private FocusTimer(Settings settings) {
        this.settings = settings;
        this.remaining = length();
    }

    private long length() {
        return settings.getInt(MINUTES) * 60_000;
    }

    private long left() {
        if (!running) {
            return remaining;
        }
        return Math.max(0, (deadline - System.nanoTime()) / 1_000_000);
    }

    private void start(Context context) {
        if (running) {
            return;
        }
        deadline = System.nanoTime() + remaining * 1_000_000;
        running = true;
        finishedAt = null;
        wake = new WakeLock(WakeKind.DISPLAY, Rikka.tr("reason"));
        context.every(TICK, TICK_MILLISECONDS, this::tick);
    }

    private void pause(Context context) {
        remaining = left();
        running = false;
        wake.close();
        wake = null;
        context.cancel(TICK);
    }

    private void toggle(Context context) {
        if (running) {
            pause(context);
        } else {
            start(context);
        }
    }

    private void tick(Context context) {
        if (left() > 0) {
            return;
        }
        pause(context);
        remaining = length();
        finishedAt = System.currentTimeMillis();
    }

    private void changeLength(long minutes) {
        try {
            settings.setInt(MINUTES, minutes);
        } catch (RikkaException refused) {
            return;
        }
        if (!running) {
            remaining = length();
        }
    }

    private void settingChanged(String key) {
        if (key.equals(MINUTES) && !running) {
            remaining = length();
        }
    }

    private void view(View view) {
        long minutes = settings.getInt(MINUTES);
        boolean adjustable = !running && !settings.isLocked(MINUTES);
        view.column(() -> {
                    view.text(Rikka.formatDuration(left(), DurationStyle.DIGITAL)).textStyle(TextRole.DISPLAY);
                    view.row(() -> {
                                view.button(Rikka.tr(running ? "pause" : "start")).onPress(this::toggle);
                                view.button(Rikka.tr("reset"))
                                        .buttonStyle(ButtonVariant.SECONDARY)
                                        .enabled(!running && remaining != length())
                                        .onPress(context -> remaining = length());
                            })
                            .gap(Rikka.SPACE_SNUG);
                    view.row(() -> {
                                view.button("−")
                                        .buttonStyle(ButtonVariant.SECONDARY)
                                        .enabled(adjustable && minutes > SHORTEST)
                                        .onPress(context -> changeLength(minutes - 1));
                                try (MessageArgs length = new MessageArgs().intValue("minutes", minutes)) {
                                    view.text(Rikka.trWith("length", length));
                                }
                                view.button("+")
                                        .buttonStyle(ButtonVariant.SECONDARY)
                                        .enabled(adjustable && minutes < LONGEST)
                                        .onPress(context -> changeLength(minutes + 1));
                            })
                            .gap(Rikka.SPACE_SNUG)
                            .alignItems(Align.CENTER);
                    if (finishedAt != null) {
                        try (MessageArgs finished = new MessageArgs().intValue("when", finishedAt)) {
                            view.text(Rikka.trWith("finished", finished)).textStyle(TextRole.CAPTION);
                        }
                    }
                })
                .gap(Rikka.SPACE_ROOMY)
                .padding(Rikka.SPACE_LOOSE);
    }

    private void shown(Context context) {
        if (startWhenShown) {
            startWhenShown = false;
            start(context);
        }
    }

    /** Starts a session when the person picks the Start action, and brings the window forward. */
    private void activate(RunningApp app, Activation activation) {
        boolean wanted = activation.getAction().equals("start");
        if (app.getWindowCount() == 0) {
            startWhenShown = wanted;
            return;
        }
        Window window = app.window(0);
        window.present();
        if (wanted && window.post(this::start) != Status.OK) {
            startWhenShown = true;
        }
    }

    public static void main(String[] arguments) {
        App app = App.fromManifest(MANIFEST).addCatalog("en.toml", ENGLISH).addCatalog("ja.toml", JAPANESE);
        FocusTimer timer = new FocusTimer(app.getSettings());
        timer.settings.onChange(timer::settingChanged);
        WindowBuilder window = new WindowBuilder(timer::view)
                .title(Rikka.tr("title"))
                .size(360, 280)
                .onStart(timer::shown);
        try {
            app.addWindow(window).onActivate(timer::activate).run();
        } catch (RikkaException exception) {
            System.err.println("focus_timer: " + exception.getMessage());
            System.exit(1);
        }
    }
}
