import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk';

import {ExtensionPreferences, gettext as _} from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';

const SOURCE_LANGUAGES = [
  {code: 'en', label: 'English'},
  {code: 'ar', label: 'Arabic'},
  {code: 'fr', label: 'French / German'},
  {code: 'ru', label: 'Russian / Ukrainian'},
  {code: 'fa', label: 'Persian'},
  {code: 'ja', label: 'Japanese'},
  {code: 'ko', label: 'Korean'},
  {code: 'hi', label: 'Hindi / Marathi / Urdu'},
];

const TARGET_LANGUAGES = [
  {code: 'ar', label: 'Arabic'},
  {code: 'en', label: 'English'},
  {code: 'fr', label: 'French'},
  {code: 'de', label: 'German'},
  {code: 'es', label: 'Spanish'},
  {code: 'tr', label: 'Turkish'},
  {code: 'ru', label: 'Russian'},
  {code: 'fa', label: 'Persian'},
  {code: 'pt', label: 'Portuguese'},
  {code: 'it', label: 'Italian'},
  {code: 'ja', label: 'Japanese'},
  {code: 'ko', label: 'Korean'},
  {code: 'hi', label: 'Hindi'},
  {code: 'ur', label: 'Urdu'},
  {code: 'zh-CN', label: 'Chinese (Simplified)'},
];

const CAPTURE_MODES = [
  {code: 'mic', label: 'Microphone'},
  {code: 'system', label: 'System Audio'},
];

export default class TinyWhisperCaptionsPreferences extends ExtensionPreferences {
  fillPreferencesWindow(window) {
    const settings = this.getSettings();

    window.search_enabled = true;
    window.set_default_size(640, 560);

    const page = new Adw.PreferencesPage({
      title: _('Captions'),
      icon_name: 'audio-input-microphone-symbolic',
    });
    window.add(page);

    const captionGroup = new Adw.PreferencesGroup({
      title: _('Live Captions'),
      description: _('Choose the spoken language and how audio is captured.'),
    });
    page.add(captionGroup);

    captionGroup.add(this._buildComboRow({
      title: _('Source Language'),
      subtitle: _('Language spoken in the audio.'),
      settings,
      key: 'source-lang',
      choices: SOURCE_LANGUAGES,
    }));

    captionGroup.add(this._buildComboRow({
      title: _('Capture Source'),
      subtitle: _('Microphone or system audio monitor sink.'),
      settings,
      key: 'capture-mode',
      choices: CAPTURE_MODES,
    }));

    const translationGroup = new Adw.PreferencesGroup({
      title: _('Translation'),
      description: _('Translate captions into another language using the free Google Translate endpoint. Falls back to the original text when offline.'),
    });
    page.add(translationGroup);

    const translateRow = new Adw.SwitchRow({
      title: _('Translation'),
      subtitle: _('Translate transcribed captions in real time.'),
    });
    settings.bind('translate-enabled', translateRow, 'active', Gio.SettingsBindFlags.DEFAULT);
    translationGroup.add(translateRow);

    translationGroup.add(this._buildComboRow({
      title: _('Target Language'),
      subtitle: _('Language captions are translated into.'),
      settings,
      key: 'target-lang',
      choices: TARGET_LANGUAGES,
    }));

    const appearanceGroup = new Adw.PreferencesGroup({
      title: _('Appearance'),
    });
    page.add(appearanceGroup);

    const fontSizeRow = new Adw.SpinRow({
      title: _('Caption Font Size'),
      subtitle: _('Size in pixels.'),
      adjustment: new Gtk.Adjustment({
        lower: 12,
        upper: 48,
        step_increment: 1,
        page_increment: 2,
      }),
    });
    settings.bind('font-size', fontSizeRow, 'value', Gio.SettingsBindFlags.DEFAULT);
    appearanceGroup.add(fontSizeRow);
  }

  _buildComboRow({title, subtitle, settings, key, choices}) {
    const row = new Adw.ComboRow({
      title,
      subtitle,
      model: Gtk.StringList.new(choices.map(c => c.label)),
    });

    const current = settings.get_string(key);
    let index = choices.findIndex(c => c.code === current);
    if (index === -1) {
      index = 0;
      settings.set_string(key, choices[0].code);
    }
    row.selected = index;

    row.connect('notify::selected', () => {
      const choice = choices[row.selected];
      if (choice && settings.get_string(key) !== choice.code)
        settings.set_string(key, choice.code);
    });

    const settingsId = settings.connect(`changed::${key}`, () => {
      const idx = choices.findIndex(c => c.code === settings.get_string(key));
      if (idx !== -1 && row.selected !== idx)
        row.selected = idx;
    });
    row.connect('destroy', () => settings.disconnect(settingsId));

    return row;
  }
}
