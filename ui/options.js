// Клик по слову: список других вариантов слова или всего предложения.

import { render, state } from './app.js';

const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

/** Что уже спрашивали: второй клик по тому же слову не тратит запрос. */
const known = new Map();
/** Слово, на которое показывает открытый список. */
let picked = null;
let turn = 0;

export function setupOptions() {
  $('output').addEventListener('click', (event) => {
    const word = event.target.closest('.word');
    // Человек выделяет текст, а не выбирает слово.
    if (!word || !getSelection().isCollapsed) return;
    open(word);
  });
  $('options-whole').addEventListener('click', () => load(picked, true));
  $('options').addEventListener('keydown', moveWithArrows);

  document.addEventListener('mousedown', (event) => {
    if (!event.target.closest('#options, .word')) closeOptions();
  });
  $('output').addEventListener('scroll', closeOptions);
  addEventListener('resize', closeOptions);
}

/** Возвращает true, если было что закрывать. */
export function closeOptions() {
  if (!picked) return false;
  picked.classList.remove('picked');
  picked = null;
  turn++;
  $('options').hidden = true;
  return true;
}

function open(word) {
  closeOptions();
  picked = word;
  word.classList.add('picked');
  $('options').hidden = false;
  load(word, false);
}

async function load(word, whole) {
  const my = ++turn;
  const { text, target } = state.result;
  const sentence = word.parentElement;
  const spot = { original: text, language: target, ...cut(sentence, word, whole) };
  const key = JSON.stringify(spot);

  $('options-list').replaceChildren();
  $('options-whole').hidden = whole;
  if (!known.has(key)) {
    say('Подбираю варианты…');
    try {
      known.set(key, await invoke('options', { spot }));
    } catch (error) {
      if (my === turn) say(error.message ?? error);
      return;
    }
  }
  if (my !== turn) return;

  const choices = known.get(key);
  say(choices.length ? '' : 'Лучше уже не скажешь: других вариантов нет.');
  const index = [...$('output').children].indexOf(sentence);
  $('options-list').replaceChildren(
    ...choices.map((choice) => {
      const button = document.createElement('button');
      button.type = 'button';
      button.textContent = choice.label;
      button.addEventListener('click', () => choose(index, choice.sentence));
      return button;
    }),
  );
  place();
  $('options-list').firstElementChild?.focus({ focusVisible: false });
}

/** Делит предложение на «до слова», само слово и «после». */
function cut(sentence, word, whole) {
  if (whole) return { before: sentence.textContent.trim(), word: '', after: '' };
  const nodes = [...sentence.childNodes];
  const at = nodes.indexOf(word);
  const join = (part) => part.map((node) => node.textContent).join('');
  return {
    before: join(nodes.slice(0, at)).trimStart(),
    word: word.textContent,
    after: join(nodes.slice(at + 1)).trimEnd(),
  };
}

function choose(index, sentence) {
  closeOptions();
  // Пробелы и переносы вокруг предложения остаются как были.
  const [, head, tail] = /^(\s*)[^]*?(\s*)$/.exec(state.result.sentences[index]);
  state.result.sentences[index] = head + sentence + tail;
  render(index);
}

function say(text) {
  $('options-status').textContent = text;
  $('options-status').hidden = !text;
  place();
}

/** Ставит список под словом, а если снизу тесно — над ним. */
function place() {
  const gap = 6;
  const word = picked.getBoundingClientRect();
  const box = $('options').getBoundingClientRect();
  const fitsBelow = word.bottom + gap + box.height < innerHeight - gap;
  const top = fitsBelow ? word.bottom + gap : word.top - gap - box.height;
  const left = Math.min(word.left - gap, innerWidth - box.width - gap);
  $('options').style.top = `${Math.max(gap, top)}px`;
  $('options').style.left = `${Math.max(gap, left)}px`;
}

function moveWithArrows(event) {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (!step) return;
  event.preventDefault();
  const buttons = [...$('options').querySelectorAll('button:not([hidden])')];
  const next = buttons.indexOf(document.activeElement) + step;
  buttons[(next + buttons.length) % buttons.length].focus();
}
