// Окно перевода: слева текст, справа перевод. Варианты слов — в options.js, настройки — в settings.js.

import { closeOptions, setupOptions } from './options.js';
import { setupSettings, showSettings } from './settings.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

/** Сколько ждать после последней буквы, мс. Вставленный текст переводится сразу. */
const TYPING_PAUSE = 900;

const input = $('input');
const output = $('output');

export const state = {
  settings: null,
  defaultModels: {},
  languages: [],
  mac: false,
  /** Перевод на экране: { key, text, source, target, sentences, first }. */
  result: null,
};

let timer;
/** Номер последнего запроса: ответы на предыдущие уже никому не нужны. */
let turn = 0;

// Настройки

export const languageName = (code) =>
  state.languages.find((language) => language.code === code)?.name ?? code;

export async function change(patch) {
  const settings = { ...state.settings, ...patch };
  // Запасной язык не должен совпасть с основным: тогда основной и запасной меняются ролями.
  if (settings.second === settings.to) {
    const old = state.settings.to;
    settings.second = old !== settings.to ? old : settings.to === 'en' ? 'ru' : 'en';
  }
  await invoke('save_settings', { settings });
  state.settings = settings;
  showLanguages();
}

function connected() {
  const { provider, connected } = state.settings;
  return provider === 'ollama' || connected.includes(provider);
}

// Языки

function showLanguages() {
  const { from, to } = state.settings;
  const detected = state.result?.source;
  $('from').value = from;
  $('to').value = to;
  $('to-text').textContent = languageName(to);
  $('from-text').textContent =
    from !== 'auto' ? languageName(from)
    : detected ? `Автоопределение: ${languageName(detected).toLowerCase()}`
    : 'Автоопределение';
}

async function changeFrom(from) {
  const { from: oldFrom, to, second } = state.settings;
  await change({ from, to: from === to ? (oldFrom === 'auto' ? second : oldFrom) : to });
  translate();
}

async function changeTo(to) {
  const { from, to: old } = state.settings;
  await change({ to, from: from === to ? old : from });
  translate();
}

/** Меняет языки местами, а перевод становится новым исходным текстом. */
async function swap() {
  const { from, to, second } = state.settings;
  if (state.result) input.value = state.result.sentences.join('');
  await change(from === 'auto' ? { to: second } : { from: to, to: from });
  translate();
}

// Перевод

export async function translate() {
  clearTimeout(timer);
  const text = input.value;
  $('clear').hidden = !text;
  const my = ++turn;
  if (!text.trim() || !connected()) {
    setBusy(false);
    return showEmpty();
  }

  const { provider, models, ollamaUrl, from, to, second } = state.settings;
  const key = JSON.stringify([text, provider, models[provider], ollamaUrl, from, to, second]);
  if (state.result?.key === key) return setBusy(false);

  closeOptions();
  setBusy(true);
  try {
    const answer = await invoke('translate', { text });
    if (my === turn) showResult(key, text, answer);
  } catch (error) {
    if (my === turn) showError(error);
  } finally {
    if (my === turn) setBusy(false);
  }
}

function setBusy(busy) {
  $('translator').classList.toggle('busy', busy);
  if (busy) $('status').textContent = 'Перевожу…';
  else if ($('status').textContent === 'Перевожу…') $('status').textContent = '';
}

function showResult(key, text, { source, target, translation }) {
  // ИИ может ответить «EN» или «en-US» вместо «en».
  [source, target] = [source, target].map((code) => code.toLowerCase().split(/[-_]/)[0]);
  const sentences = split(translation, target, 'sentence').map((part) => part.segment);
  state.result = { key, text, source, target, sentences, first: [...sentences] };

  showLanguages();
  show('output');
  render();
  $('status').textContent =
    target !== state.settings.to
      ? `Текст и так на нужном языке, перевёл на ${languageName(target).toLowerCase()}`
      : '';
}

/** Режет текст на предложения или слова по правилам языка. */
function split(text, language, granularity) {
  let segmenter;
  try {
    segmenter = new Intl.Segmenter(language, { granularity });
  } catch {
    segmenter = new Intl.Segmenter('en', { granularity });
  }
  return [...segmenter.segment(text)];
}

/** Рисует перевод: каждое предложение — отдельный кусок, каждое слово в нём кликабельно. */
export function render(changed = -1) {
  const { sentences, first, target } = state.result;
  output.lang = target;
  output.replaceChildren(
    ...sentences.map((text, index) => {
      const sentence = document.createElement('span');
      sentence.className = index === changed ? 'sentence changed' : 'sentence';
      for (const { segment, isWordLike } of split(text, target, 'word')) {
        if (!isWordLike) {
          sentence.append(segment);
          continue;
        }
        const word = document.createElement('span');
        word.className = 'word';
        word.textContent = segment;
        sentence.append(word);
      }
      return sentence;
    }),
  );
  $('undo').hidden = sentences.every((text, index) => text === first[index]);
}

// Правая половина: либо перевод, либо сообщение

function show(what) {
  output.hidden = what !== 'output';
  $('notice').hidden = what !== 'notice';
  $('copy').hidden = what !== 'output';
  if (what !== 'output') $('undo').hidden = true;
}

function showNotice(text, { bad = false, button = '', action } = {}) {
  state.result = null;
  showLanguages();
  closeOptions();
  show('notice');
  $('status').textContent = '';
  $('notice').classList.toggle('bad', bad);
  $('notice-text').textContent = text;
  $('notice-button').hidden = !button;
  $('notice-button').textContent = button;
  $('notice-button').onclick = action;
}

function showEmpty() {
  if (connected()) {
    showNotice('Здесь появится перевод. Доказывать, что ты не бот, не придётся.');
  } else {
    showNotice('Сначала подключи ИИ, он и будет переводить. Проще всего начать с Gemini: ключ бесплатный.', {
      button: 'Подключить',
      action: showSettings,
    });
  }
}

function showError(error) {
  const { kind, message } = typeof error === 'string' ? { message: error } : error;
  const buttons = {
    settings: { button: 'Открыть настройки', action: showSettings },
    retry: { button: 'Попробовать ещё раз', action: translate },
  };
  showNotice(message, { bad: true, ...buttons[kind] });
}

async function copy() {
  await invoke('copy', { text: state.result.sentences.join('') });
  $('copy').textContent = 'Скопировано';
  setTimeout(() => ($('copy').textContent = 'Копировать'), 1500);
}

// Запуск

function listenToWindow() {
  input.addEventListener('input', (event) => {
    const pasted = ['insertFromPaste', 'insertFromDrop'].includes(event.inputType);
    clearTimeout(timer);
    if (pasted || !input.value.trim()) return translate();
    $('clear').hidden = false;
    timer = setTimeout(translate, TYPING_PAUSE);
  });
  $('clear').addEventListener('click', () => {
    input.value = '';
    input.focus();
    translate();
  });
  $('undo').addEventListener('click', () => {
    state.result.sentences = [...state.result.first];
    closeOptions();
    render();
  });
  $('copy').addEventListener('click', copy);
  $('swap').addEventListener('click', swap);
  $('from').addEventListener('change', (event) => changeFrom(event.target.value));
  $('to').addEventListener('change', (event) => changeTo(event.target.value));
  $('open-settings').addEventListener('click', showSettings);

  // Esc закрывает верхнее: варианты, потом настройки, потом само окно.
  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape') return;
    if (closeOptions()) return;
    if (!$('settings').hidden) return $('close-settings').click();
    invoke('hide');
  });
  // Если что-то сломалось мимо обработчиков, пусть это хотя бы будет видно.
  addEventListener('unhandledrejection', ({ reason }) => {
    $('status').textContent = reason?.message ?? String(reason);
  });
  // Меню «Назад / Обновить» от встроенного браузера тут ни к чему, а в тексте пригодится.
  document.addEventListener('contextmenu', (event) => {
    if (!event.target.closest('textarea, input, #output, .note')) event.preventDefault();
  });

  // Окно вызвали: старый текст выделен, так что вставка сразу его заменит.
  listen('shown', () => {
    if (!$('settings').hidden) return;
    closeOptions();
    input.focus();
    input.select();
  });
  listen('open-settings', showSettings);
}

async function start() {
  const { settings, defaultModels, languages, mac, ...system } = await invoke('start');
  Object.assign(state, { settings, defaultModels, languages, mac });

  const options = languages.map(({ code, name }) => new Option(name, code));
  $('from').replaceChildren(new Option('Автоопределение', 'auto'), ...options);
  $('to').replaceChildren(...options.map((option) => option.cloneNode(true)));
  showEmpty();

  setupOptions();
  setupSettings(system);
  listenToWindow();
  input.focus();
}

start();
