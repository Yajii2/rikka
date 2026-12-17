#define _POSIX_C_SOURCE 200809L

#include <rikka/rikka.h>

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static const char MANIFEST[] =
    "id = \"org.rikka.examples.focus_timer\"\n"
    "name = { default = \"Focus Timer\", ja = \"集中タイマー\" }\n"
    "summary = { default = \"Count down a focus session\", ja = \"集中する時間を計る\" }\n"
    "icon = \"timer\"\n"
    "color = \"#c2410c\"\n"
    "categories = [\"Utility\"]\n"
    "\n"
    "[[settings]]\n"
    "key = \"minutes\"\n"
    "default = 25\n"
    "summary = { default = \"Length of a session in minutes\", ja = \"1 回の長さ (分)\" }\n"
    "minimum = 1\n"
    "maximum = 120\n"
    "\n"
    "[[actions]]\n"
    "id = \"start\"\n"
    "name = { default = \"Start a session\", ja = \"集中を始める\" }\n"
    "icon = \"play_arrow\"\n";

static const char ENGLISH[] =
    "title = \"Focus Timer\"\n"
    "start = \"Start\"\n"
    "pause = \"Pause\"\n"
    "reset = \"Reset\"\n"
    "length = \"{minutes, plural, one {# minute} other {# minutes}}\"\n"
    "finished = \"Finished at {when, time, short}\"\n"
    "reason = \"A focus session is running\"\n";

static const char JAPANESE[] =
    "title = \"集中タイマー\"\n"
    "start = \"開始\"\n"
    "pause = \"一時停止\"\n"
    "reset = \"リセット\"\n"
    "length = \"{minutes, plural, other {# 分}}\"\n"
    "finished = \"{when, time, short} に終了\"\n"
    "reason = \"集中タイマーが動いています\"\n";

#define MINUTES "minutes"
#define TICK "tick"
enum { TICK_MILLISECONDS = 250, SHORTEST = 1, LONGEST = 120 };

/* A focus session: counting down while it runs, keeping the display awake. */
typedef struct {
    rk_settings *settings;
    bool running;
    int64_t deadline;
    int64_t remaining;
    bool finished;
    int64_t finished_at;
    rk_wake_lock *wake;
    bool start_when_shown;
} timer;

static int64_t milliseconds_of(clockid_t clock) {
    struct timespec now;
    clock_gettime(clock, &now);
    return (int64_t)now.tv_sec * 1000 + now.tv_nsec / 1000000;
}

static int64_t length(const timer *state) {
    return rk_settings_get_int(state->settings, RK_STR(MINUTES)) * 60 * 1000;
}

static int64_t left(const timer *state) {
    if (!state->running) {
        return state->remaining;
    }
    int64_t remaining = state->deadline - milliseconds_of(CLOCK_MONOTONIC);
    return remaining > 0 ? remaining : 0;
}

/* Shows an owned string as the text of an element, then releases it. */
static void show(rk_view *view, rk_string text) {
    rk_text(view, (rk_str){text.data, text.length});
    rk_string_free(text);
}

static void label(rk_view *view, const char *key) {
    rk_string text = rk_tr(rk_cstr(key));
    rk_button(view, (rk_str){text.data, text.length});
    rk_string_free(text);
}

static void tick(rk_context *context, void *userdata);

static void start(rk_context *context, void *userdata) {
    timer *state = userdata;
    if (state->running) {
        return;
    }
    state->deadline = milliseconds_of(CLOCK_MONOTONIC) + state->remaining;
    state->running = true;
    state->finished = false;
    rk_string reason = rk_tr(RK_STR("reason"));
    state->wake = rk_wake_lock_new(RK_WAKE_KIND_DISPLAY, (rk_str){reason.data, reason.length});
    rk_string_free(reason);
    rk_context_every(context, RK_STR(TICK), TICK_MILLISECONDS, tick, state, NULL);
}

static void pause_timer(rk_context *context, timer *state) {
    state->remaining = left(state);
    state->running = false;
    rk_wake_lock_unref(state->wake);
    state->wake = NULL;
    rk_context_cancel(context, RK_STR(TICK));
}

static void tick(rk_context *context, void *userdata) {
    timer *state = userdata;
    if (left(state) > 0) {
        return;
    }
    pause_timer(context, state);
    state->remaining = length(state);
    state->finished_at = milliseconds_of(CLOCK_REALTIME);
    state->finished = true;
}

static void toggle(rk_context *context, void *userdata) {
    timer *state = userdata;
    if (state->running) {
        pause_timer(context, state);
    } else {
        start(context, state);
    }
}

static void reset(rk_context *context, void *userdata) {
    (void)context;
    timer *state = userdata;
    state->remaining = length(state);
}

static void change_length(timer *state, int64_t minutes) {
    if (rk_settings_set_int(state->settings, RK_STR(MINUTES), minutes) == RK_STATUS_OK && !state->running) {
        state->remaining = length(state);
    }
}

static void shorter(rk_context *context, void *userdata) {
    (void)context;
    timer *state = userdata;
    change_length(state, rk_settings_get_int(state->settings, RK_STR(MINUTES)) - 1);
}

static void longer(rk_context *context, void *userdata) {
    (void)context;
    timer *state = userdata;
    change_length(state, rk_settings_get_int(state->settings, RK_STR(MINUTES)) + 1);
}

static void setting_changed(rk_str key, void *userdata) {
    timer *state = userdata;
    if (key.length == strlen(MINUTES) && memcmp(key.data, MINUTES, key.length) == 0 && !state->running) {
        state->remaining = length(state);
    }
}

static void view(rk_view *view, void *userdata) {
    timer *state = userdata;
    int64_t minutes = rk_settings_get_int(state->settings, RK_STR(MINUTES));
    bool adjustable = !state->running && !rk_settings_is_locked(state->settings, RK_STR(MINUTES));

    rk_column_begin(view);
    rk_gap(view, RK_SPACE_ROOMY);
    rk_padding(view, RK_SPACE_LOOSE);
    {
        show(view, rk_format_duration((uint64_t)left(state), RK_DURATION_STYLE_DIGITAL));
        rk_text_style(view, RK_TEXT_ROLE_DISPLAY);

        rk_row_begin(view);
        rk_gap(view, RK_SPACE_SNUG);
        {
            label(view, state->running ? "pause" : "start");
            rk_on_press(view, toggle, state, NULL);

            label(view, "reset");
            rk_button_style(view, RK_BUTTON_VARIANT_SECONDARY);
            rk_enabled(view, !state->running && state->remaining != length(state));
            rk_on_press(view, reset, state, NULL);
        }
        rk_end(view);

        rk_row_begin(view);
        rk_gap(view, RK_SPACE_SNUG);
        rk_align_items(view, RK_ALIGN_CENTER);
        {
            rk_button(view, RK_STR("−"));
            rk_button_style(view, RK_BUTTON_VARIANT_SECONDARY);
            rk_enabled(view, adjustable && minutes > SHORTEST);
            rk_on_press(view, shorter, state, NULL);

            rk_message_args *args = rk_message_args_new();
            rk_message_args_set_int(args, RK_STR("minutes"), minutes);
            show(view, rk_tr_with(RK_STR("length"), args));
            rk_message_args_free(args);

            rk_button(view, RK_STR("+"));
            rk_button_style(view, RK_BUTTON_VARIANT_SECONDARY);
            rk_enabled(view, adjustable && minutes < LONGEST);
            rk_on_press(view, longer, state, NULL);
        }
        rk_end(view);

        if (state->finished) {
            rk_message_args *args = rk_message_args_new();
            rk_message_args_set_int(args, RK_STR("when"), state->finished_at);
            show(view, rk_tr_with(RK_STR("finished"), args));
            rk_message_args_free(args);
            rk_text_style(view, RK_TEXT_ROLE_CAPTION);
        }
    }
    rk_end(view);
}

static void shown(rk_context *context, void *userdata) {
    timer *state = userdata;
    if (state->start_when_shown) {
        state->start_when_shown = false;
        start(context, state);
    }
}

/* Starts a session when the person picks the Start action, and brings the window forward. */
static void activate(rk_running_app *app, rk_activation *activation, void *userdata) {
    timer *state = userdata;
    rk_string action = rk_activation_action(activation);
    bool wanted = strcmp(action.data, "start") == 0;
    rk_string_free(action);
    if (rk_running_app_window_count(app) == 0) {
        state->start_when_shown = wanted;
        return;
    }
    rk_window *window = rk_running_app_window(app, 0);
    rk_window_present(window);
    if (wanted && rk_window_post(window, start, state, NULL) != RK_STATUS_OK) {
        state->start_when_shown = true;
    }
    rk_window_unref(window);
}

int main(void) {
    rk_app *app = rk_app_new_manifest(rk_cstr(MANIFEST));
    rk_app_add_catalog(app, RK_STR("en.toml"), rk_cstr(ENGLISH));
    rk_app_add_catalog(app, RK_STR("ja.toml"), rk_cstr(JAPANESE));

    timer state = {0};
    state.settings = rk_app_settings(app);
    state.remaining = length(&state);
    rk_settings_on_change(state.settings, setting_changed, &state, NULL);

    rk_window_builder *window = rk_window_builder_new(view, &state, NULL);
    rk_string title = rk_tr(RK_STR("title"));
    rk_window_builder_set_title(window, (rk_str){title.data, title.length});
    rk_string_free(title);
    rk_window_builder_set_size(window, 360, 280);
    rk_window_builder_on_start(window, shown, &state, NULL);
    rk_app_add_window(app, window);
    rk_app_on_activate(app, activate, &state, NULL);

    rk_status status = rk_app_run(app);
    rk_wake_lock_unref(state.wake);
    rk_settings_unref(state.settings);
    if (status != RK_STATUS_OK) {
        rk_str error = rk_last_error();
        fprintf(stderr, "focus_timer: %.*s\n", (int)error.length, error.data);
        return 1;
    }
    return 0;
}
