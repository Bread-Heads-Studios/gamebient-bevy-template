use gamebient_game::game::replay::selftest::{SELFTEST_TICKS, record_scripted_run};
use gamebient_game::game::replay::{Ended, Replay, verify};

#[test]
fn recorded_run_replays_to_the_same_verdict() {
    let replay = record_scripted_run();
    assert_eq!(replay.ticks, SELFTEST_TICKS);
    let v = verify(&replay);
    assert!(
        v.matches,
        "{v:?} vs claimed score {} checksum {}",
        replay.score, replay.checksum
    );
    assert_eq!(v.ended, Ended::InputExhausted);
    assert_eq!(v.ticks, SELFTEST_TICKS);
}

#[test]
fn tampered_inputs_do_not_verify() {
    // Deliberately NOT "flip one bit in runs[0]". That shape passes
    // vacuously in any game that opens on an intro card or a title plaque:
    // tick-1 input moves nothing, so the tampered replay reproduces the
    // claimed checksum exactly and the test reports "tampering detected"
    // when what it actually detected was nothing at all. (Grand Theft
    // Auto-Reply's 2.4 s shift card is the worked example.)
    //
    // Tamper over the BACK HALF of the runs instead, and in the shape a
    // cheat would take: strip every press edge (`latched`), toggle two
    // non-opposing D-pad bits in `held` and reverse the stick, i.e. claim a
    // score off inputs that were never played. Two bits, not all four: XOR
    // with UP|DOWN|LEFT|RIGHT turns an idle D-pad into four held directions
    // that cancel to zero movement, so a script that steers by the analog
    // axis (Dough.io's bot) came out untouched and this test passed on
    // nothing. Toggling UP|RIGHT always moves the D-pad vector, and negating
    // the axis moves an analog script. Assert on the checksum as well as on
    // `matches`, so the test fails for the right reason — a changed verdict,
    // not a decode error.
    let replay = record_scripted_run();

    // Guard against vacuity from the other end: if the untampered replay did
    // not verify, "the tampered one does not" would prove nothing.
    let honest = verify(&replay);
    assert!(
        honest.matches,
        "the untampered replay must verify before tampering proves anything: {honest:?}"
    );

    const TOGGLE: u16 = 0b1001; // Buttons::UP | Buttons::RIGHT

    let mut tampered = replay.clone();
    let half = tampered.runs.len() / 2;
    assert!(
        tampered.runs.len() >= 2,
        "the selftest script produced {} input run(s); it needs to vary its \
         input enough to have a back half to tamper with",
        tampered.runs.len()
    );
    for run in &mut tampered.runs[half..] {
        run.latched = 0;
        run.held ^= TOGGLE;
        run.ax = run.ax.saturating_neg();
        run.ay = run.ay.saturating_neg();
    }
    assert_ne!(
        tampered.runs, replay.runs,
        "the tamper changed nothing; the script's back half presses no buttons"
    );

    let v = verify(&tampered);
    assert!(
        !v.matches,
        "a replay with its back half's inputs rewritten still verified: {v:?}"
    );
    assert_ne!(
        v.checksum, tampered.checksum,
        "the re-simulated checksum equals the claimed one, so `matches: false` \
         came from the score alone (or from nothing) — the tamper did not \
         change what the sim did: {v:?}"
    );
}

#[test]
fn committed_fixture_still_verifies() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/selftest.gxr"))
        .expect("run `cargo run --features verify --bin verify -- --selftest --write tests/fixtures/selftest.gxr`");
    let replay = Replay::decode(&bytes).unwrap();
    let v = verify(&replay);
    assert!(
        v.matches,
        "sim changed: regenerate the fixture with --selftest --write (see docs/replay-verification.md)\n{v:?}"
    );
}

#[test]
fn wasm_fixture_decodes_and_claims_the_selftest_tick_count_native_cannot_verify_it() {
    // `tests/fixtures/selftest-wasm.gxr` is recorded *by the wasm verifier
    // module* (`node tools/verify_fixture.mjs --record …` after
    // `tools/build_verify.sh`), which is what makes CI's fixture gate
    // wasm-vs-wasm. Native code deliberately does not re-simulate it: for a
    // game whose sim calls sin/cos/powf the native checksum may differ from
    // the wasm one by an ulp that snowballs, and asserting `matches` here
    // would reintroduce exactly the native-vs-wasm comparison the wasm
    // fixture exists to replace. What native CAN check is that the file is
    // present, decodes as GXR1, and claims the tick count the current
    // script produces -- which catches a stale or truncated fixture and a
    // SELFTEST_TICKS change nobody regenerated for.
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/selftest-wasm.gxr"
    ))
    .expect(
        "run `bash tools/build_verify.sh && node tools/verify_fixture.mjs \
         --record tests/fixtures/selftest-wasm.gxr`",
    );
    let replay = Replay::decode(&bytes).expect("selftest-wasm.gxr decodes as GXR1");
    assert_eq!(
        replay.ticks, SELFTEST_TICKS,
        "the wasm fixture is stale; regenerate it (see docs/replay-verification.md)"
    );
}

#[test]
fn the_two_fixtures_record_the_same_run() {
    // Both fixtures are recordings of one scripted run of this game's sim,
    // so the header fields the script and the game fix must be equal:
    // `content` (the test level, the test rules and every tunable's start
    // value), `ticks` and `seed`. `score` and `checksum` are deliberately
    // not compared: native libm and wasm may round a transcendental
    // differently (docs/replay-verification.md, "Two fixtures").
    //
    // What this catches natively, before a deploy: a game made from the
    // template that regenerated `selftest.gxr` (`cargo test` asks for that)
    // and left `selftest-wasm.gxr` as the template's, which then fails
    // `build_web.sh`'s replay gate on the first deploy. What it cannot
    // catch: a sim change that moves none of these fields. Only the wasm
    // gate sees that, so re-record the wasm fixture after every sim change.
    let read = |name: &str| {
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        Replay::decode(&bytes).unwrap_or_else(|e| panic!("{path}: {e:?}"))
    };
    let native = read("selftest.gxr");
    let wasm = read("selftest-wasm.gxr");
    const REGENERATE: &str = "tests/fixtures/selftest-wasm.gxr and selftest.gxr are not \
         recordings of the same run, so one of them is stale (in a new game, the wasm one \
         is still the template's). Regenerate both: \
         `cargo run --features verify --bin verify -- --selftest --write tests/fixtures/selftest.gxr`, \
         then `bash tools/build_verify.sh && node tools/verify_fixture.mjs --record \
         tests/fixtures/selftest-wasm.gxr` (see docs/replay-verification.md)";
    assert_eq!(
        wasm.content, native.content,
        "content differs: {REGENERATE}"
    );
    assert_eq!(wasm.ticks, native.ticks, "ticks differ: {REGENERATE}");
    assert_eq!(wasm.seed, native.seed, "seed differs: {REGENERATE}");
}
