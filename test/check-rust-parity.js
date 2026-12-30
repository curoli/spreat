// Run the actual legacy rules and compare both the exact Rust FIFO API and
// the optimized search API. The web game is the reference for normal moves
// and terminal snapshots, but its old 700-firing cutoff is not a game rule.
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const { spawnSync } = require("node:child_process");
const assert = require("node:assert/strict");
const root = path.join(__dirname, "..");
const c = vm.createContext({ window: {}, Math, console, setTimeout, clearTimeout });
for (const file of ["board.js", "players.js", "rules.js"]) {
  vm.runInContext(fs.readFileSync(path.join(root, "src/game", file), "utf8"), c);
}
const {SpreatPlayers: players, SpreatRules: rules} = c.window;
const diagram = (p) => p.fields.map(f => f.atomCount + ":" + (f.owner ?? "-")).join(",");
const lines = [];
let seed = 0x5eed2026;
let skipped = 0;
const rand = n => { seed = (Math.imul(seed,1664525)+1013904223)>>>0; return seed%n; };

function record(state, target) {
  const result = rules.buildMoveResult(state, target);
  // A state returned at the legacy safety cap is not an authoritative stable
  // result. Fail closed: never pass it to the new search as if stable.
  if (result.state.winner === null && rules.getExplodableFieldIds(result.state).length) {
    skipped++;
    return result;
  }
  const explosions = [];
  for(let i=1;i<result.steps.length;i++) {
    const before = result.steps[i-1].fields;
    const after = result.steps[i].fields;
    const decreased = after.filter((v,j) => v.atomCount < before[j].atomCount);
    assert.equal(decreased.length,1);
    explosions.push(decreased[0].id);
  }
  lines.push([state.boardSize,state.players.length,state.currentPlayer,diagram(state),target,
              result.state.winner??"-",result.state.currentPlayer,diagram(result.state),explosions.join(",")].join("\t"));
  return result;
}

let fixture = rules.createInitialState(3, players.createPlayers(2));
for(const target of [0,1,36,1,0,1,0]) fixture=record(fixture,target).state;
assert.equal(fixture.winner,0);
assert.equal(fixture.fields[1].atomCount,4);

for(const radius of [1,2,3,5,7]) for(const count of [2,3,6]) {
  for(let game=0;game<2;game++) {
    let state=rules.createInitialState(radius,players.createPlayers(count));
    while(state.winner===null) {
      const legal=rules.getPlayableFieldIds(state);
      assert(legal.length>0);
      if(state.moveCount%17===0) {
        for(const target of legal) record(state,target);
      }
      const result=rules.buildMoveResult(state,legal[rand(legal.length)]);
      if(result.state.winner===null && rules.getExplodableFieldIds(result.state).length) {
        skipped++;break;
      }
      state=result.state;
    }
  }
}
const run=spawnSync("cargo",["run","--quiet","--locked","--example","legacy_parity","-p","spreat-core"],{
  cwd:root,input:lines.join("\n")+"\n",encoding:"utf8",maxBuffer:10*1024*1024,
});
if(run.error || run.status!==0) throw new Error(run.error || run.stderr || "Rust parity test failed");
process.stdout.write(run.stdout);
console.log("Legacy safety-cap positions excluded: "+skipped);
