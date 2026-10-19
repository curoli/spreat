const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const { parseHTML } = require("linkedom");

function createUi() {
  const { window, document } = parseHTML(
    '<!doctype html><html><body><svg xmlns="http://www.w3.org/2000/svg"></svg></body></html>',
  );
  const context = vm.createContext({
    window,
    document,
    setTimeout,
    clearTimeout,
    setInterval,
    clearInterval,
    performance,
  });

  for (const file of [
    "public/javascripts/d3.min.js",
    "src/game/board.js",
    "src/game/players.js",
    "src/game/rules.js",
    "src/ui/renderBoard.js",
    "src/ui/renderAtoms.js",
  ]) {
    vm.runInContext(
      fs.readFileSync(path.join(__dirname, "..", file), "utf8"),
      context,
      { filename: file },
    );
    if (file === "public/javascripts/d3.min.js") {
      window.d3 = context.d3;
    }
  }

  return {
    window,
    svg: document.querySelector("svg"),
    state: window.SpreatRules.createInitialState(
      2,
      window.SpreatPlayers.createPlayers(),
    ),
  };
}

test("board events pass field IDs with the D3 event signature", () => {
  const { window, svg, state } = createUi();
  const clicks = [];
  const hovers = [];
  window.SpreatRenderBoard.renderBoard(svg, state, {}, {
    onFieldClick: (fieldId) => clicks.push(fieldId),
    onFieldHover: (fieldId) => hovers.push(fieldId),
  });

  const field = svg.querySelectorAll(".spreat-field")[3];
  field.dispatchEvent(new window.Event("click"));
  field.dispatchEvent(new window.Event("mouseenter"));
  field.dispatchEvent(new window.Event("mouseleave"));

  assert.deepEqual(clicks, [state.fields[3].id]);
  assert.deepEqual(hovers, [state.fields[3].id, null]);
});

test("board data joins add and remove fields when board size changes", () => {
  const { window, svg, state } = createUi();
  const handlers = { onFieldClick() {}, onFieldHover() {} };
  const largerState = window.SpreatRules.createInitialState(3, state.players);

  for (const nextState of [state, largerState, state]) {
    window.SpreatRenderBoard.renderBoard(svg, nextState, {}, handlers);
    assert.equal(
      svg.querySelectorAll(".spreat-field").length,
      nextState.fields.length,
    );
  }
});

test("atom joins animate both new and existing atoms and remove old ones", async () => {
  const { window, svg, state } = createUi();
  const field = state.fields[0];
  field.owner = 0;
  field.atomCount = 1;
  const render = () =>
    window.SpreatRenderAtoms.renderAtoms(svg, state, { duration: 0 }).end();

  await render();
  const firstAtom = svg.querySelector("circle");
  assert.equal(firstAtom.getAttribute("cx"), String(field.x));
  assert.equal(firstAtom.getAttribute("cy"), String(field.y));
  assert.equal(firstAtom.getAttribute("r"), "7");

  field.owner = 1;
  field.atomCount = 3;
  await render();
  assert.equal(svg.querySelectorAll("circle").length, 3);
  assert.equal(svg.querySelector("circle"), firstAtom);
  for (const atom of svg.querySelectorAll("circle")) {
    assert.equal(
      window.d3.color(atom.getAttribute("fill")).formatRgb(),
      window.d3.color(state.players[1].color).formatRgb(),
    );
    assert.ok(Number.isFinite(Number(atom.getAttribute("cx"))));
  }

  field.owner = null;
  field.atomCount = 0;
  await render();
  assert.equal(svg.querySelectorAll("circle").length, 0);
});

test("new atoms appear at their target positions before animation starts", async () => {
  const { window, svg, state } = createUi();
  const field = state.fields[0];
  field.owner = 0;
  field.atomCount = 1;
  const { renderAtoms, getAtomLayout } = window.SpreatRenderAtoms;
  const options = { duration: 40, fieldRadius: 15 };

  let transition = renderAtoms(svg, state, options);
  const firstAtom = svg.querySelector("circle");
  assert.equal(firstAtom.getAttribute("cx"), String(field.x));
  assert.equal(firstAtom.getAttribute("cy"), String(field.y));
  assert.equal(firstAtom.getAttribute("r"), "7");
  assert.equal(firstAtom.getAttribute("fill"), state.players[0].color);
  await transition.end();

  field.atomCount = 3;
  transition = renderAtoms(svg, state, options);
  const layout = getAtomLayout(field, field.atomCount, options);
  const atoms = svg.querySelectorAll("circle");
  assert.equal(atoms.length, 3);
  assert.equal(atoms[0], firstAtom);
  assert.equal(firstAtom.getAttribute("cx"), String(field.x));
  assert.equal(firstAtom.getAttribute("cy"), String(field.y));
  for (let index = 1; index < atoms.length; index += 1) {
    assert.equal(atoms[index].getAttribute("cx"), String(layout[index].x));
    assert.equal(atoms[index].getAttribute("cy"), String(layout[index].y));
    assert.equal(atoms[index].getAttribute("r"), "7");
  }
  await transition.end();
  assert.equal(firstAtom.getAttribute("cy"), String(layout[0].y));
});

test("a replacement atom render interrupts the preceding animation", async () => {
  const { window, svg, state } = createUi();
  state.fields[0].owner = 0;
  state.fields[0].atomCount = 1;
  const previous = window.SpreatRenderAtoms.renderAtoms(svg, state, {
    duration: 1000,
  }).end();
  const interrupted = assert.rejects(previous, () => true);

  await window.SpreatRenderAtoms.renderAtoms(svg, state, { duration: 0 }).end();
  await interrupted;
  assert.equal(svg.querySelectorAll("circle").length, 1);
});
