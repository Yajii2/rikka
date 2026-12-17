package main

import (
	"fmt"
	"os"
	"time"

	rikka "github.com/project-rikka/rikka/sdk/bindings/go"
)

const manifest = `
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
`

const english = `
title = "Focus Timer"
start = "Start"
pause = "Pause"
reset = "Reset"
length = "{minutes, plural, one {# minute} other {# minutes}}"
finished = "Finished at {when, time, short}"
reason = "A focus session is running"
`

const japanese = `
title = "集中タイマー"
start = "開始"
pause = "一時停止"
reset = "リセット"
length = "{minutes, plural, other {# 分}}"
finished = "{when, time, short} に終了"
reason = "集中タイマーが動いています"
`

const (
	minutesKey       = "minutes"
	tickKey          = "tick"
	tickMilliseconds = 250
	shortest         = 1
	longest          = 120
)

// timer is a focus session: counting down while it runs, keeping the display awake.
type timer struct {
	settings       *rikka.Settings
	deadline       time.Time
	running        bool
	remaining      time.Duration
	finishedAt     int64
	finished       bool
	wake           *rikka.WakeLock
	startWhenShown bool
}

func (t *timer) length() time.Duration {
	return time.Duration(t.settings.GetInt(minutesKey)) * time.Minute
}

func (t *timer) left() time.Duration {
	if !t.running {
		return t.remaining
	}
	return max(0, time.Until(t.deadline))
}

func (t *timer) start(context *rikka.Context) {
	if t.running {
		return
	}
	t.deadline = time.Now().Add(t.remaining)
	t.running = true
	t.finished = false
	t.wake = rikka.NewWakeLock(rikka.WakeKindDisplay, rikka.Tr("reason"))
	context.Every(tickKey, tickMilliseconds, t.tick)
}

func (t *timer) pause(context *rikka.Context) {
	t.remaining = t.left()
	t.running = false
	t.wake.Stop()
	t.wake = nil
	context.Cancel(tickKey)
}

func (t *timer) toggle(context *rikka.Context) {
	if t.running {
		t.pause(context)
	} else {
		t.start(context)
	}
}

func (t *timer) tick(context *rikka.Context) {
	if t.left() > 0 {
		return
	}
	t.pause(context)
	t.remaining = t.length()
	t.finishedAt = time.Now().UnixMilli()
	t.finished = true
}

func (t *timer) changeLength(minutes int64) {
	if t.settings.SetInt(minutesKey, minutes) == nil && !t.running {
		t.remaining = t.length()
	}
}

func (t *timer) settingChanged(key string) {
	if key == minutesKey && !t.running {
		t.remaining = t.length()
	}
}

func (t *timer) view(view *rikka.View) {
	minutes := t.settings.GetInt(minutesKey)
	adjustable := !t.running && !t.settings.IsLocked(minutesKey)
	view.Column(func() {
		left := uint64(t.left().Milliseconds())
		view.Text(rikka.FormatDuration(left, rikka.DurationStyleDigital)).TextStyle(rikka.TextRoleDisplay)
		view.Row(func() {
			label := "start"
			if t.running {
				label = "pause"
			}
			view.Button(rikka.Tr(label)).OnPress(t.toggle)
			view.Button(rikka.Tr("reset")).
				ButtonStyle(rikka.ButtonVariantSecondary).
				Enabled(!t.running && t.remaining != t.length()).
				OnPress(func(*rikka.Context) { t.remaining = t.length() })
		}).Gap(rikka.SpaceSnug)
		view.Row(func() {
			view.Button("−").
				ButtonStyle(rikka.ButtonVariantSecondary).
				Enabled(adjustable && minutes > shortest).
				OnPress(func(*rikka.Context) { t.changeLength(minutes - 1) })
			view.Text(rikka.TrWith("length", rikka.NewMessageArgs().Int("minutes", minutes)))
			view.Button("+").
				ButtonStyle(rikka.ButtonVariantSecondary).
				Enabled(adjustable && minutes < longest).
				OnPress(func(*rikka.Context) { t.changeLength(minutes + 1) })
		}).Gap(rikka.SpaceSnug).AlignItems(rikka.AlignCenter)
		if t.finished {
			finished := rikka.NewMessageArgs().Int("when", t.finishedAt)
			view.Text(rikka.TrWith("finished", finished)).TextStyle(rikka.TextRoleCaption)
		}
	}).Gap(rikka.SpaceRoomy).Padding(rikka.SpaceLoose)
}

func (t *timer) shown(context *rikka.Context) {
	if t.startWhenShown {
		t.startWhenShown = false
		t.start(context)
	}
}

// activate starts a session when the person picks the Start action, and brings the window
// forward when the timer is started again.
func (t *timer) activate(app *rikka.RunningApp, activation *rikka.Activation) {
	wanted := activation.Action() == "start"
	if app.WindowCount() == 0 {
		t.startWhenShown = wanted
		return
	}
	window := app.Window(0)
	window.Present()
	if wanted && window.Post(t.start) != nil {
		t.startWhenShown = true
	}
}

func main() {
	app := rikka.NewAppFromManifest(manifest).AddCatalog("en.toml", english).AddCatalog("ja.toml", japanese)
	state := &timer{settings: app.Settings()}
	state.remaining = state.length()
	state.settings.OnChange(state.settingChanged)
	window := rikka.NewWindowBuilder(state.view).Title(rikka.Tr("title")).Size(360, 280).OnStart(state.shown)
	if err := app.AddWindow(window).OnActivate(state.activate).Run(); err != nil {
		fmt.Fprintf(os.Stderr, "focus_timer: %v\n", err)
		os.Exit(1)
	}
}
