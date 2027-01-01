import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {Extension, gettext as _} from 'resource:///org/gnome/shell/extensions/extension.js';

const CAPTION_FILE = '/tmp/tinyasr-captions/current.txt';
const POLL_INTERVAL_MS = 350;
const CAPTION_BOTTOM_MARGIN = 96;

const TinyWhisperIndicator = GObject.registerClass(
class TinyWhisperIndicator extends PanelMenu.Button {
  _init(extension) {
    super._init(0.0, _('Tiny Whisper Captions'));

    this._extension = extension;

    const box = new St.BoxLayout({
      style_class: 'panel-status-menu-box',
      y_align: Clutter.ActorAlign.CENTER,
    });

    const icon = new St.Icon({
      icon_name: 'audio-input-microphone-symbolic',
      style_class: 'system-status-icon tiny-whisper-panel-icon',
    });
    const label = new St.Label({
      text: _('Tiny Whisper Captions'),
      style_class: 'tiny-whisper-panel-label',
      y_align: Clutter.ActorAlign.CENTER,
    });

    box.add_child(icon);
    box.add_child(label);
    this.add_child(box);
    this.label = label;
    this.icon = icon;
  }
});

export default class TinyWhisperCaptionsExtension extends Extension {
  enable() {
    this._settings = this.getSettings();
    this._running = false;
    this._worker = null;
    this._workerPid = 0;
    this._pollId = 0;
    this._lastText = '';
    this._settingsSignals = [];

    this._buildIndicator();
    this._buildCaptionOverlay();

    this._settingsSignals.push(
      this._settings.connect('changed::source-lang', () => {
        this._syncMenu();
        if (this._running)
          this._restartWorker();
      }),
      this._settings.connect('changed::target-lang', () => {
        this._syncMenu();
        if (this._running)
          this._restartWorker();
      }),
      this._settings.connect('changed::translate-enabled', () => {
        this._syncMenu();
        this._updatePillStyle();
        if (this._running)
          this._restartWorker();
      }),
      this._settings.connect('changed::capture-mode', () => {
        this._syncMenu();
        if (this._running)
          this._restartWorker();
      }),
      this._settings.connect('changed::font-size', () => {
        this._applyFontSize();
      })
    );

    this._syncMenu();
    this._applyFontSize();
  }

  disable() {
    this._stopPolling();
    this._stopWorker();
    this._destroyCaptionOverlay();

    if (this._settingsSignals) {
      for (const id of this._settingsSignals)
        this._settings.disconnect(id);
      this._settingsSignals = [];
    }

    if (this._indicator) {
      this._indicator.destroy();
      this._indicator = null;
    }

    this._settings = null;
    this._running = false;
  }

  _buildIndicator() {
    this._indicator = new TinyWhisperIndicator(this);
    Main.panel.addToStatusArea(this.uuid, this._indicator, 0, 'right');

    this._liveCaptionsItem = new PopupMenu.PopupSwitchMenuItem(
      _('Toggle Live Captions'), false);
    this._liveCaptionsItem.connect('toggled', (_item, state) => {
      if (state !== this._running)
        this._setRunning(state);
    });
    this._indicator.menu.addMenuItem(this._liveCaptionsItem);

    this._translateItem = new PopupMenu.PopupSwitchMenuItem(
      _('Toggle Translation'), this._settings.get_boolean('translate-enabled'));
    this._translateItem.connect('toggled', (_item, state) => {
      if (this._settings.get_boolean('translate-enabled') !== state)
        this._settings.set_boolean('translate-enabled', state);
    });
    this._indicator.menu.addMenuItem(this._translateItem);

    this._captureMenu = new PopupMenu.PopupSubMenuMenuItem(_('Capture Source'));
    this._captureItems = {};
    for (const [mode, label] of [['mic', _('Microphone')], ['system', _('System Audio')]]) {
      const item = new PopupMenu.PopupMenuItem(label, { reactive: true });
      item.connect('activate', () => {
        if (this._settings.get_string('capture-mode') !== mode)
          this._settings.set_string('capture-mode', mode);
      });
      this._captureMenu.menu.addMenuItem(item);
      this._captureItems[mode] = item;
    }
    this._indicator.menu.addMenuItem(this._captureMenu);

    this._indicator.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

    const prefsItem = new PopupMenu.PopupMenuItem(_('Open Preferences'));
    prefsItem.connect('activate', () => this.openPreferences());
    this._indicator.menu.addMenuItem(prefsItem);
  }

  _buildCaptionOverlay() {
    this._captionBox = new St.BoxLayout({
      style_class: 'tiny-whisper-caption-pill',
      vertical: false,
      x_expand: false,
      y_expand: false,
      reactive: false,
      can_focus: false,
    });

    this._captionLabel = new St.Label({
      text: '',
      style_class: 'tiny-whisper-caption-label',
      reactive: false,
      can_focus: false,
    });
    this._captionLabel.clutter_text.line_wrap = true;
    this._captionLabel.clutter_text.line_wrap_mode = 0;
    this._captionLabel.clutter_text.ellipsize = 0;

    this._captionBox.add_child(this._captionLabel);
    this._captionBox.visible = false;

    Main.layoutManager.addTopChrome(this._captionBox, {
      affectsInputRegion: false,
      trackFullscreen: false,
    });

    this._layoutSignals = [
      Main.layoutManager.connect('monitors-changed', () => this._placeCaption()),
      Main.layoutManager.connect('workareas-changed', () => this._placeCaption()),
    ];
    this._boxSignals = [
      this._captionBox.connect('notify::width', () => this._placeCaption()),
      this._captionBox.connect('notify::height', () => this._placeCaption()),
    ];
  }

  _destroyCaptionOverlay() {
    this._stopPolling();

    if (this._boxSignals && this._captionBox) {
      for (const id of this._boxSignals)
        this._captionBox.disconnect(id);
      this._boxSignals = [];
    }
    if (this._layoutSignals) {
      for (const id of this._layoutSignals)
        Main.layoutManager.disconnect(id);
      this._layoutSignals = [];
    }
    if (this._captionBox) {
      Main.layoutManager.removeChrome(this._captionBox);
      this._captionBox.destroy();
      this._captionBox = null;
      this._captionLabel = null;
    }
  }

  _applyFontSize() {
    if (!this._captionLabel)
      return;
    const size = this._settings.get_int('font-size');
    this._captionLabel.set_style(`font-size: ${size}px;`);
    this._placeCaption();
  }

  _syncMenu() {
    const translate = this._settings.get_boolean('translate-enabled');
    if (this._translateItem && this._translateItem.state !== translate)
      this._translateItem.setToggleState(translate);

    const mode = this._settings.get_string('capture-mode');
    for (const [key, item] of Object.entries(this._captureItems))
      item.setOrnament(key === mode ? PopupMenu.PopupMenuOrnament.CHECK : PopupMenu.PopupMenuOrnament.NONE);
  }

  _updatePillStyle() {
    if (!this._captionBox)
      return;
    const translate = this._settings.get_boolean('translate-enabled');
    if (translate)
      this._captionBox.add_style_class_name('tiny-whisper-translated');
    else
      this._captionBox.remove_style_class_name('tiny-whisper-translated');
  }

  _placeCaption() {
    if (!this._captionBox || !this._captionBox.visible)
      return;
    const monitor = Main.layoutManager.primaryMonitor;
    if (!monitor)
      return;

    const maxWidth = Math.max(240, monitor.width - 160);
    const [, naturalWidth] = this._captionBox.get_preferred_width(-1);
    const [, naturalHeight] = this._captionBox.get_preferred_height(-1);
    const width = Math.min(naturalWidth, maxWidth);

    const x = monitor.x + Math.round((monitor.width - width) / 2);
    const y = monitor.y + monitor.height - naturalHeight - CAPTION_BOTTOM_MARGIN;
    this._captionBox.set_position(x, y);
  }

  _setRunning(running) {
    if (running === this._running) {
      if (this._liveCaptionsItem && this._liveCaptionsItem.state !== running)
        this._liveCaptionsItem.setToggleState(running);
      return;
    }

    this._running = running;

    if (this._liveCaptionsItem && this._liveCaptionsItem.state !== running)
      this._liveCaptionsItem.setToggleState(running);

    if (running) {
      this._workerPid = 0;
      this._startWorker();
      this._startPolling();
      if (this._indicator) {
        this._indicator.icon.icon_name = 'media-record-symbolic';
        this._indicator.icon.add_style_class_name('tiny-whisper-listening');
      }
    } else {
      this._stopWorker();
      this._stopPolling();
      this._hideCaption();
      if (this._indicator) {
        this._indicator.icon.icon_name = 'audio-input-microphone-symbolic';
        this._indicator.icon.remove_style_class_name('tiny-whisper-listening');
      }
    }
  }

  _workerPath() {
    return GLib.build_filenamev([this.path, 'captions-worker.sh']);
  }

  _startWorker() {
    this._stopWorker();

    const workerPath = this._workerPath();
    if (!GLib.file_test(workerPath, GLib.FileTest.EXISTS)) {
      console.error(`Tiny Whisper Captions: worker not found at ${workerPath}`);
      return;
    }

    try {
      const launcher = new Gio.SubprocessLauncher({
        flags: Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE,
      });
      launcher.setenv('TINYASR_SOURCE_LANG', this._settings.get_string('source-lang'), true);
      launcher.setenv('TINYASR_TARGET_LANG', this._settings.get_string('target-lang'), true);
      launcher.setenv('TINYASR_TRANSLATE', this._settings.get_boolean('translate-enabled') ? 'true' : 'false', true);
      launcher.setenv('TINYASR_CAPTURE_MODE', this._settings.get_string('capture-mode'), true);
      launcher.setenv('TINYASR_SCHEMA_DIR', GLib.build_filenamev([this.path, 'schemas']), true);

      this._worker = launcher.spawnv(['/bin/bash', workerPath]);
      this._workerPid = this._worker.get_identifier();
    } catch (error) {
      console.error(`Tiny Whisper Captions: failed to start worker: ${error}`);
      this._worker = null;
      this._workerPid = 0;
    }
  }

  _stopWorker() {
    if (!this._worker)
      return;

    const worker = this._worker;
    this._worker = null;
    this._workerPid = 0;

    try {
      worker.send_signal(15);
    } catch (_error) {
      // Process already exited.
    }

    GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1200, () => {
      try {
        worker.force_exit();
      } catch (_error) {
        // Already exited cleanly.
      }
      return GLib.SOURCE_REMOVE;
    });
  }

  _restartWorker() {
    if (!this._running)
      return;
    this._stopWorker();
    this._startWorker();
  }

  _startPolling() {
    this._stopPolling();
    this._pollId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, POLL_INTERVAL_MS, () => {
      this._readCaption();
      return GLib.SOURCE_CONTINUE;
    });
  }

  _stopPolling() {
    if (this._pollId) {
      GLib.source_remove(this._pollId);
      this._pollId = 0;
    }
  }

  _readCaption() {
    let text = '';
    try {
      const [ok, bytes] = GLib.file_get_contents(CAPTION_FILE);
      if (!ok)
        return;
      const decoder = new TextDecoder('utf-8', { fatal: false });
      text = decoder.decode(bytes).trim();
    } catch (_error) {
      return;
    }

    if (!text || text === this._lastText)
      return;

    this._lastText = text;
    if (!this._captionLabel || !this._captionBox)
      return;

    this._captionLabel.set_text(text);
    this._captionBox.show();
    this._captionBox.set_opacity(0);
    this._captionBox.ease({
      opacity: 255,
      duration: 180,
      mode: Clutter.AnimationMode.EASE_OUT_QUAD,
    });
    this._placeCaption();
  }

  _hideCaption() {
    this._lastText = '';
    if (!this._captionBox)
      return;
    this._captionBox.hide();
    if (this._captionLabel)
      this._captionLabel.set_text('');
  }
}
