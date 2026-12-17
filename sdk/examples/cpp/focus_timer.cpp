#include <rikka/rikka.hpp>

#include <algorithm>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <optional>
#include <string_view>
#include <utility>

namespace {

constexpr std::string_view manifest = R"toml(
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
)toml";

constexpr std::string_view english = R"toml(
title = "Focus Timer"
start = "Start"
pause = "Pause"
reset = "Reset"
length = "{minutes, plural, one {# minute} other {# minutes}}"
finished = "Finished at {when, time, short}"
reason = "A focus session is running"
)toml";

constexpr std::string_view japanese = R"toml(
title = "集中タイマー"
start = "開始"
pause = "一時停止"
reset = "リセット"
length = "{minutes, plural, other {# 分}}"
finished = "{when, time, short} に終了"
reason = "集中タイマーが動いています"
)toml";

constexpr std::string_view minutes_key = "minutes";
constexpr std::string_view tick_key = "tick";
constexpr std::uint32_t tick_milliseconds = 250;
constexpr std::int64_t shortest = 1;
constexpr std::int64_t longest = 120;

using Clock = std::chrono::steady_clock;
using std::chrono::milliseconds;

// A focus session: counting down while it runs, keeping the display awake.
class Timer {
public:
    explicit Timer(rikka::Settings settings) : settings_(std::move(settings)), remaining_(length()) {}

    void start(rikka::Context& context) {
        if (deadline_) {
            return;
        }
        deadline_ = Clock::now() + remaining_;
        finished_at_.reset();
        wake_.emplace(rikka::WakeKind::display, rikka::tr("reason"));
        context.every(tick_key, tick_milliseconds, [this](rikka::Context& ticked) { tick(ticked); });
    }

    void setting_changed(std::string_view key) {
        if (key == minutes_key && !deadline_) {
            remaining_ = length();
        }
    }

    void declare(rikka::View& view) {
        const std::int64_t minutes = settings_.get_int(minutes_key);
        const bool running = deadline_.has_value();
        const bool adjustable = !running && !settings_.is_locked(minutes_key);
        view.column([&] {
                const auto shown = static_cast<std::uint64_t>(left().count());
                view.text(rikka::format_duration(shown, rikka::DurationStyle::digital))
                    .text_style(rikka::TextRole::display);
                view.row([&] {
                        view.button(rikka::tr(running ? "pause" : "start")).on_press([this](rikka::Context& context) {
                            if (deadline_) {
                                pause(context);
                            } else {
                                start(context);
                            }
                        });
                        view.button(rikka::tr("reset"))
                            .button_style(rikka::ButtonVariant::secondary)
                            .enabled(!running && remaining_ != length())
                            .on_press([this](rikka::Context&) { remaining_ = length(); });
                    })
                    .gap(rikka::space_snug);
                view.row([&] {
                        view.button("−")
                            .button_style(rikka::ButtonVariant::secondary)
                            .enabled(adjustable && minutes > shortest)
                            .on_press([this, minutes](rikka::Context&) { change_length(minutes - 1); });
                        view.text(rikka::tr_with("length", rikka::MessageArgs().int_("minutes", minutes)));
                        view.button("+")
                            .button_style(rikka::ButtonVariant::secondary)
                            .enabled(adjustable && minutes < longest)
                            .on_press([this, minutes](rikka::Context&) { change_length(minutes + 1); });
                    })
                    .gap(rikka::space_snug)
                    .align_items(rikka::Align::center);
                if (finished_at_) {
                    view.text(rikka::tr_with("finished", rikka::MessageArgs().int_("when", *finished_at_)))
                        .text_style(rikka::TextRole::caption);
                }
            })
            .gap(rikka::space_roomy)
            .padding(rikka::space_loose);
    }

    void shown(rikka::Context& context) {
        if (std::exchange(start_when_shown_, false)) {
            start(context);
        }
    }

    // Starts a session when the person picks the Start action, and brings the window forward.
    void activate(rikka::RunningApp& app, rikka::Activation& activation) {
        const bool wanted = activation.action() == "start";
        if (app.window_count() == 0) {
            start_when_shown_ = wanted;
            return;
        }
        rikka::Window window = app.window(0);
        window.present();
        if (wanted && window.post([this](rikka::Context& context) { start(context); }) != rikka::Status::ok) {
            start_when_shown_ = true;
        }
    }

private:
    [[nodiscard]] milliseconds length() const {
        return std::chrono::minutes(settings_.get_int(minutes_key));
    }

    [[nodiscard]] milliseconds left() const {
        if (!deadline_) {
            return remaining_;
        }
        return std::max(milliseconds(0), std::chrono::duration_cast<milliseconds>(*deadline_ - Clock::now()));
    }

    void pause(rikka::Context& context) {
        remaining_ = left();
        deadline_.reset();
        wake_.reset();
        context.cancel(tick_key);
    }

    void tick(rikka::Context& context) {
        if (left() > milliseconds(0)) {
            return;
        }
        pause(context);
        remaining_ = length();
        finished_at_ = std::chrono::duration_cast<milliseconds>(std::chrono::system_clock::now().time_since_epoch())
                           .count();
    }

    void change_length(std::int64_t minutes) {
        try {
            settings_.set_int(minutes_key, minutes);
        } catch (const rikka::Error&) {
            return;
        }
        if (!deadline_) {
            remaining_ = length();
        }
    }

    mutable rikka::Settings settings_;
    std::optional<Clock::time_point> deadline_;
    milliseconds remaining_;
    std::optional<std::int64_t> finished_at_;
    std::optional<rikka::WakeLock> wake_;
    bool start_when_shown_ = false;
};

}  // namespace

int main() {
    rikka::App app = rikka::App::from_manifest(manifest).add_catalog("en.toml", english).add_catalog("ja.toml", japanese);
    Timer timer(app.settings());
    app.settings().on_change([&timer](std::string_view key) { timer.setting_changed(key); });
    rikka::WindowBuilder window([&timer](rikka::View& view) { timer.declare(view); });
    window.title(rikka::tr("title"))
        .size(360, 280)
        .on_start([&timer](rikka::Context& context) { timer.shown(context); });

    try {
        std::move(app)
            .add_window(std::move(window))
            .on_activate([&timer](rikka::RunningApp& running, rikka::Activation& activation) {
                timer.activate(running, activation);
            })
            .run();
    } catch (const rikka::Error& error) {
        std::fprintf(stderr, "focus_timer: %s\n", error.what());
        return 1;
    }
    return 0;
}
