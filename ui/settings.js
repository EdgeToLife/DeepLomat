// Настройки: кто переводит, ключ, модель, запасной язык, горячая клавиша, автозапуск.
// Всё сохраняется сразу.

import { change, state, translate } from './app.js';

const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

const PROVIDERS = {
  gemini: {
    name: 'Google Gemini',
    price: 'Бесплатно, с дневным лимитом',
    note: 'На бесплатном тарифе Google может использовать тексты, чтобы улучшать свои продукты. Рабочее и личное лучше переводить другим ИИ.',
  },
  openai: {
    name: 'OpenAI (ChatGPT)',
    price: 'Платно, по расходу',
    note: 'Нужен ключ OpenAI API. Подписка ChatGPT его не заменяет: у API отдельный баланс.',
  },
  claude: {
    name: 'Claude',
    price: 'Платно, по расходу',
    note: 'Нужен ключ Claude API. Подписка его не заменяет, но на тарифах Max и Ultra есть ежемесячные кредиты для API.',
  },
  ollama: {
    name: 'Ollama',
    price: 'Бесплатно, на твоём компьютере',
    note: 'Текст никуда не уходит. Установи Ollama и скачай модель, например: ollama pull gemma4:e4b',
  },
};

let capturing = false;

export function setupSettings({ hotkeyError, autostart }) {
  $('providers').append(...Object.entries(PROVIDERS).map(providerRow));
  $('second').replaceChildren(...state.languages.map(({ code, name }) => new Option(name, code)));

  $('close-settings').addEventListener('click', hideSettings);
  $('key-form').addEventListener('submit', saveKey);
  $('delete-key').addEventListener('click', deleteKey);
  $('address-form').addEventListener('submit', saveAddress);
  for (const id of ['key-page', 'ollama-page']) {
    $(id).addEventListener('click', () => invoke('open_key_page', { provider: state.settings.provider }));
  }
  $('model').addEventListener('change', () => saveModel($('model').value));
  $('second').addEventListener('change', () => change({ second: $('second').value }));

  $('hotkey').addEventListener('click', startCapture);
  $('hotkey').addEventListener('blur', stopCapture);
  document.addEventListener('keydown', capture, true);
  $('autostart').checked = autostart;
  $('autostart').addEventListener('change', saveAutostart);
  showHotkey();
  if (hotkeyError) saySystem(hotkeyError, true);
}

export function showSettings() {
  toggle(true);
  showProvider();
  // Язык перевода запасным быть не может.
  for (const option of $('second').options) option.disabled = option.value === state.settings.to;
  $('second').value = state.settings.second;
}

function hideSettings() {
  stopCapture();
  toggle(false);
  $('input').focus();
  translate();
}

function toggle(open) {
  for (const id of ['settings', 'settings-title', 'close-settings']) $(id).hidden = !open;
  for (const id of ['translator', 'from-side', 'to-side']) $(id).hidden = open;
}

// ИИ

function providerRow([id, { name, price }]) {
  const row = document.createElement('label');
  row.className = 'provider';
  const radio = document.createElement('input');
  radio.type = 'radio';
  radio.name = 'provider';
  radio.value = id;
  radio.addEventListener('change', async () => {
    await change({ provider: id });
    showProvider();
  });
  const text = document.createElement('span');
  const title = document.createElement('b');
  title.textContent = name;
  const small = document.createElement('small');
  small.textContent = price;
  text.append(title, small);
  row.append(radio, text);
  return row;
}

function showProvider() {
  const { provider, connected, ollamaUrl } = state.settings;
  const local = provider === 'ollama';
  const hasKey = connected.includes(provider);
  document.querySelector(`input[name=provider][value=${provider}]`).checked = true;
  $('provider-name').textContent = PROVIDERS[provider].name;
  $('provider-note').textContent = PROVIDERS[provider].note;

  $('key-form').hidden = local;
  $('address-form').hidden = !local;
  $('address').value = ollamaUrl;
  $('key').value = '';
  $('key').placeholder = hasKey ? 'Ключ сохранён' : 'Вставь ключ';
  $('delete-key').hidden = !hasKey;
  say('');
  showModels([]);
  if (local || hasKey) loadModels();
  else $('key').focus();
}

/** Показывает модели. Выбранная всегда в списке, даже если сервис её не назвал. */
function showModels(names) {
  const { provider, models } = state.settings;
  const current = models[provider] ?? state.defaultModels[provider];
  const all = current && !names.includes(current) ? [current, ...names] : names;
  $('model').replaceChildren(...all.map((name) => new Option(name)));
  $('model').value = current;
  $('model-field').hidden = !all.length;
}

async function loadModels() {
  const { provider } = state.settings;
  try {
    const names = await invoke('models', { provider });
    if (provider !== state.settings.provider) return;
    if (provider === 'ollama') await pickLocalModel(names);
    showModels(names);
  } catch (error) {
    if (provider === state.settings.provider) say(error.message, true);
  }
}

/** У Ollama нет модели по умолчанию: берём первую из скачанных. */
async function pickLocalModel(names) {
  if (!names.length) return say('Ollama работает, но моделей в ней нет. Скачай хотя бы одну.', true);
  if (!names.includes(state.settings.models.ollama)) await saveModel(names[0]);
  say('Ollama на связи, можно переводить.');
}

const saveModel = (name) =>
  change({ models: { ...state.settings.models, [state.settings.provider]: name } });

async function saveKey(event) {
  event.preventDefault();
  const { provider } = state.settings;
  const key = $('key').value.trim();
  if (!key) return $('key').focus();
  say('Проверяю ключ…');
  try {
    const names = await invoke('save_key', { provider, key });
    state.settings.connected = [...new Set([...state.settings.connected, provider])];
    showProvider();
    showModels(names);
    say('Ключ работает, можно переводить.');
  } catch (error) {
    say(error.message, true);
  }
}

async function deleteKey() {
  const { provider } = state.settings;
  try {
    await invoke('save_key', { provider, key: '' });
    state.settings.connected = state.settings.connected.filter((id) => id !== provider);
    showProvider();
  } catch (error) {
    say(error.message, true);
  }
}

async function saveAddress(event) {
  event.preventDefault();
  say('Проверяю адрес…');
  await change({ ollamaUrl: $('address').value.trim() });
  loadModels();
}

function say(text, bad = false) {
  $('provider-status').textContent = text;
  $('provider-status').classList.toggle('bad', bad);
}

// Горячая клавиша и автозапуск

function showHotkey() {
  const keys = state.settings.hotkey.split('+').map((key) => key.replace(/^(Key|Digit)/, ''));
  const signs = { Ctrl: '⌃', Alt: '⌥', Shift: '⇧', Super: '⌘' };
  $('hotkey').textContent = state.mac
    ? keys.map((key) => signs[key] ?? key).join('')
    : keys.join(' + ').replace('Super', 'Win');
}

function startCapture() {
  capturing = true;
  $('hotkey').textContent = 'Нажми новое сочетание…';
  saySystem('');
}

function stopCapture() {
  capturing = false;
  showHotkey();
}

async function capture(event) {
  if (!capturing) return;
  event.preventDefault();
  event.stopPropagation();
  if (event.key === 'Escape') return stopCapture();
  // Нажали только Ctrl или Alt: ждём основную клавишу.
  if (['Control', 'Alt', 'Shift', 'Meta', 'AltGraph'].includes(event.key)) return;

  const helpers = [
    event.ctrlKey && 'Ctrl',
    event.altKey && 'Alt',
    event.shiftKey && 'Shift',
    event.metaKey && 'Super',
  ].filter(Boolean);
  const enough = helpers.some((key) => key !== 'Shift') || /^F\d+$/.test(event.code);
  if (!enough) return saySystem(`Добавь ${state.mac ? '⌃, ⌥ или ⌘' : 'Ctrl или Alt'}, иначе клавиша перестанет печатать.`, true);

  try {
    await change({ hotkey: [...helpers, event.code].join('+') });
    saySystem('');
  } catch (error) {
    saySystem(error, true);
  }
  stopCapture();
}

async function saveAutostart() {
  const box = $('autostart');
  try {
    await invoke('set_autostart', { on: box.checked });
    saySystem('');
  } catch (error) {
    box.checked = !box.checked;
    saySystem(error, true);
  }
}

function saySystem(text, bad = false) {
  $('system-status').textContent = text;
  $('system-status').classList.toggle('bad', bad);
}
