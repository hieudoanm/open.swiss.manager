/* @ts-self-types="./swiss_wasm.d.ts" */

/**
 * Render one of the local administration/print reports:
 * alphabetical, starting-rank, pairings, results, cross-table,
 * round-robin-cross-table, match-cards, category-prizes, money-prizes,
 * pairing-checklist, team-composition, board-performance, team-validation,
 * or title-norms.
 * @param {string} kind
 * @param {string} meta_json
 * @param {string} players_json
 * @param {number} round
 * @returns {string}
 */
export function admin_report_json(kind, meta_json, players_json, round) {
  let deferred6_0;
  let deferred6_1;
  try {
    const val4 = +round;
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        kind,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.admin_report_json(
      ptr0,
      len0,
      ptr1,
      len1,
      ptr2,
      len2,
      val4
    );
    var ptr5 = ret[0];
    var len5 = ret[1];
    if (ret[3]) {
      ptr5 = 0;
      len5 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred6_0 = ptr5;
    deferred6_1 = len5;
    return getStringFromWasm0(ptr5, len5);
  } finally {
    wasm.__wbindgen_free(deferred6_0, deferred6_1, 1);
  }
}

/**
 * Parse publicly visible chess-results.com pairing/result HTML for one round.
 * Returns JSON rows keyed by the displayed starting numbers so callers can
 * merge online-entered results back into local pairings.
 * @param {string} html
 * @param {number} round
 * @returns {string}
 */
export function chess_results_results_json(html, round) {
  let deferred4_0;
  let deferred4_1;
  try {
    const val2 = +round;
    const ptr0 = passStringToWasm0(
      html,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.chess_results_results_json(ptr0, len0, val2);
    var ptr3 = ret[0];
    var len3 = ret[1];
    if (ret[3]) {
      ptr3 = 0;
      len3 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred4_0 = ptr3;
    deferred4_1 = len3;
    return getStringFromWasm0(ptr3, len3);
  } finally {
    wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
  }
}

/**
 * Serialize one round as chess-results.com result-upload XML.
 * Players must carry chess_results_uid values (importable from the server's
 * alphabetic XML export).
 * @param {string} players_json
 * @param {string} tournament_number
 * @param {string} security_id
 * @param {number} round
 * @returns {string}
 */
export function chess_results_xml_json(
  players_json,
  tournament_number,
  security_id,
  round
) {
  let deferred6_0;
  let deferred6_1;
  try {
    const val4 = +round;
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        tournament_number,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        security_id,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.chess_results_xml_json(
      ptr0,
      len0,
      ptr1,
      len1,
      ptr2,
      len2,
      val4
    );
    var ptr5 = ret[0];
    var len5 = ret[1];
    if (ret[3]) {
      ptr5 = 0;
      len5 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred6_0 = ptr5;
    deferred6_1 = len5;
    return getStringFromWasm0(ptr5, len5);
  } finally {
    wasm.__wbindgen_free(deferred6_0, deferred6_1, 1);
  }
}

/**
 * Generate an English Chess Federation text rating report. `options_json`
 * contains eventCode/officer/treasurer contact data and optional time-control
 * overrides using the camelCase desktop field names.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} options_json
 * @returns {string}
 */
export function ecf_report_json(meta_json, players_json, options_json) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        options_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.ecf_report_json(ptr0, len0, ptr1, len1, ptr2, len2);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Generate the deterministic TRF(x) interchange input consumed by an exact
 * external Dutch pairing engine. `unavailable_ids_json` contains core player
 * ids that must receive a no-pairing target-round cell (withdrawn/inactive or
 * otherwise unavailable players). `engine` is `bbp` or `javafo` and selects
 * the small result-code compatibility differences between those engines.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {number} target_round
 * @param {string} unavailable_ids_json
 * @param {string} engine
 * @returns {string}
 */
export function external_pairing_input_json(
  meta_json,
  players_json,
  target_round,
  unavailable_ids_json,
  engine
) {
  let deferred7_0;
  let deferred7_1;
  try {
    const val5 = +target_round;
    let ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        unavailable_ids_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
      ptr3 = passStringToWasm0(
        engine,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len3 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr3) {
        wasm.__wbindgen_free(ptr3, len3 * 1, 1);
      }
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.external_pairing_input_json(
      ptr0,
      len0,
      ptr1,
      len1,
      val5,
      ptr2,
      len2,
      ptr3,
      len3
    );
    var ptr6 = ret[0];
    var len6 = ret[1];
    if (ret[3]) {
      ptr6 = 0;
      len6 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred7_0 = ptr6;
    deferred7_1 = len6;
    return getStringFromWasm0(ptr6, len6);
  } finally {
    wasm.__wbindgen_free(deferred7_0, deferred7_1, 1);
  }
}

/**
 * Validate and parse the simple white/black pairing-list output produced by
 * bbpPairings or JaVaFo. Output is a JSON array of core Pairing objects with
 * external pairing numbers translated back to the input player ids.
 * @param {string} output
 * @param {string} players_json
 * @param {number} target_round
 * @returns {string}
 */
export function external_pairing_parse_json(
  output,
  players_json,
  target_round
) {
  let deferred5_0;
  let deferred5_1;
  try {
    const val3 = +target_round;
    let ptr0, len0, ptr1, len1;
    try {
      ptr0 = passStringToWasm0(
        output,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.external_pairing_parse_json(ptr0, len0, ptr1, len1, val3);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Validate and generate the ICU foreign-tournament CSV report. `options_json`
 * uses `website` for the publicly verifiable tournament address.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} options_json
 * @returns {string}
 */
export function icu_report_json(meta_json, players_json, options_json) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        options_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.icu_report_json(ptr0, len0, ptr1, len1, ptr2, len2);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Validate ICU export data and return a JSON array of local validation errors.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} options_json
 * @returns {string}
 */
export function icu_validate_json(meta_json, players_json, options_json) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        options_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.icu_validate_json(ptr0, len0, ptr1, len1, ptr2, len2);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Parse a rating-list/player import (auto-detects FIDE-style XML, TRF16, or CSV)
 * and serialize the normalized player records as JSON.
 * @param {string} input
 * @returns {string}
 */
export function import_players_json(input) {
  let deferred3_0;
  let deferred3_1;
  try {
    const ptr0 = passStringToWasm0(
      input,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.import_players_json(ptr0, len0);
    var ptr2 = ret[0];
    var len2 = ret[1];
    if (ret[3]) {
      ptr2 = 0;
      len2 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred3_0 = ptr2;
    deferred3_1 = len2;
    return getStringFromWasm0(ptr2, len2);
  } finally {
    wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
  }
}

/**
 * Validate and generate the KNSB national fixed-width rating report.
 * `options_json` uses `contact` for the required director/submitter name and
 * e-mail address.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} options_json
 * @returns {string}
 */
export function knsb_report_json(meta_json, players_json, options_json) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        options_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.knsb_report_json(ptr0, len0, ptr1, len1, ptr2, len2);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Validate KNSB export data and return a JSON array of local validation errors.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} options_json
 * @returns {string}
 */
export function knsb_validate_json(meta_json, players_json, options_json) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        options_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.knsb_validate_json(ptr0, len0, ptr1, len1, ptr2, len2);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Diff local/remote player histories. Input shape is the same as offline_merge_json.
 * @param {string} input_json
 * @returns {string}
 */
export function offline_diff_json(input_json) {
  let deferred3_0;
  let deferred3_1;
  try {
    const ptr0 = passStringToWasm0(
      input_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.offline_diff_json(ptr0, len0);
    var ptr2 = ret[0];
    var len2 = ret[1];
    if (ret[3]) {
      ptr2 = 0;
      len2 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred3_0 = ptr2;
    deferred3_1 = len2;
    return getStringFromWasm0(ptr2, len2);
  } finally {
    wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
  }
}

/**
 * Merge remote/offline player state into local state. Input is a JSON object
 * `{ "local": [...], "remote": [...] }` and output is the merged player array.
 * @param {string} input_json
 * @returns {string}
 */
export function offline_merge_json(input_json) {
  let deferred3_0;
  let deferred3_1;
  try {
    const ptr0 = passStringToWasm0(
      input_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.offline_merge_json(ptr0, len0);
    var ptr2 = ret[0];
    var len2 = ret[1];
    if (ret[3]) {
      ptr2 = 0;
      len2 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred3_0 = ptr2;
    deferred3_1 = len2;
    return getStringFromWasm0(ptr2, len2);
  } finally {
    wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
  }
}

/**
 * Encode a complete offline tournament-state package.
 * @param {string} meta_json
 * @param {string} players_json
 * @returns {string}
 */
export function offline_package_json(meta_json, players_json) {
  let deferred4_0;
  let deferred4_1;
  try {
    let ptr0, len0, ptr1, len1;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.offline_package_json(ptr0, len0, ptr1, len1);
    var ptr3 = ret[0];
    var len3 = ret[1];
    if (ret[3]) {
      ptr3 = 0;
      len3 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred4_0 = ptr3;
    deferred4_1 = len3;
    return getStringFromWasm0(ptr3, len3);
  } finally {
    wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
  }
}

/**
 * Encode a complete offline tournament-state package including deterministic
 * schedule creation options. `options_json` is an object with optional
 * `groups`, `third_place`, and `legs` fields.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} options_json
 * @returns {string}
 */
export function offline_package_with_options_json(
  meta_json,
  players_json,
  options_json
) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        options_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.offline_package_with_options_json(
      ptr0,
      len0,
      ptr1,
      len1,
      ptr2,
      len2
    );
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Pair the next Swiss round.
 * Input: JSON array of TournamentPlayer { player, points, games }.
 * Output: JSON array of Pairing { round, white_id, black_id, bye }.
 * @param {string} players_json
 * @param {number} round
 * @returns {string}
 */
export function pair_round_json(players_json, round) {
  let deferred4_0;
  let deferred4_1;
  try {
    const val2 = +round;
    const ptr0 = passStringToWasm0(
      players_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.pair_round_json(ptr0, len0, val2);
    var ptr3 = ret[0];
    var len3 = ret[1];
    if (ret[3]) {
      ptr3 = 0;
      len3 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred4_0 = ptr3;
    deferred4_1 = len3;
    return getStringFromWasm0(ptr3, len3);
  } finally {
    wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
  }
}

/**
 * Pair a Swiss round with explicit options.
 * `acceleration`: none | baku. `total_rounds` is required for Baku virtual points.
 * @param {string} players_json
 * @param {number} round
 * @param {number} total_rounds
 * @param {string} acceleration
 * @returns {string}
 */
export function pair_round_options_json(
  players_json,
  round,
  total_rounds,
  acceleration
) {
  let deferred6_0;
  let deferred6_1;
  try {
    const val3 = +round;
    const val4 = +total_rounds;
    let ptr0, len0, ptr1, len1;
    try {
      ptr0 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        acceleration,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.pair_round_options_json(
      ptr0,
      len0,
      val3,
      val4,
      ptr1,
      len1
    );
    var ptr5 = ret[0];
    var len5 = ret[1];
    if (ret[3]) {
      ptr5 = 0;
      len5 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred6_0 = ptr5;
    deferred6_1 = len5;
    return getStringFromWasm0(ptr5, len5);
  } finally {
    wasm.__wbindgen_free(deferred6_0, deferred6_1, 1);
  }
}

/**
 * Adjust PGN metadata against a tournament and return annotation-preserving PGN text.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} input
 * @param {boolean} ignore_round
 * @returns {string}
 */
export function pgn_adjust_text(meta_json, players_json, input, ignore_round) {
  let deferred6_0;
  let deferred6_1;
  try {
    const val4 = +ignore_round;
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        input,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.pgn_adjust_text(ptr0, len0, ptr1, len1, ptr2, len2, val4);
    var ptr5 = ret[0];
    var len5 = ret[1];
    if (ret[3]) {
      ptr5 = 0;
      len5 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred6_0 = ptr5;
    deferred6_1 = len5;
    return getStringFromWasm0(ptr5, len5);
  } finally {
    wasm.__wbindgen_free(deferred6_0, deferred6_1, 1);
  }
}

/**
 * Build a structured, validated PGN import plan against tournament game
 * histories (including pending pairings when supplied by the caller).
 * @param {string} players_json
 * @param {string} input
 * @param {boolean} lenient
 * @returns {string}
 */
export function pgn_import_plan_json(players_json, input, lenient) {
  let deferred5_0;
  let deferred5_1;
  try {
    const val3 = +lenient;
    let ptr0, len0, ptr1, len1;
    try {
      ptr0 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        input,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.pgn_import_plan_json(ptr0, len0, ptr1, len1, val3);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Serialize completed games as annotation-preserving PGN.
 * @param {string} meta_json
 * @param {string} players_json
 * @returns {string}
 */
export function pgn_json(meta_json, players_json) {
  let deferred4_0;
  let deferred4_1;
  try {
    let ptr0, len0, ptr1, len1;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.pgn_json(ptr0, len0, ptr1, len1);
    var ptr3 = ret[0];
    var len3 = ret[1];
    if (ret[3]) {
      ptr3 = 0;
      len3 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred4_0 = ptr3;
    deferred4_1 = len3;
    return getStringFromWasm0(ptr3, len3);
  } finally {
    wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
  }
}

/**
 * Parse and validate PGN into annotation-preserving game/tag JSON.
 * @param {string} input
 * @returns {string}
 */
export function pgn_parse_json(input) {
  let deferred3_0;
  let deferred3_1;
  try {
    const ptr0 = passStringToWasm0(
      input,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.pgn_parse_json(ptr0, len0);
    var ptr2 = ret[0];
    var len2 = ret[1];
    if (ret[3]) {
      ptr2 = 0;
      len2 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred3_0 = ptr2;
    deferred3_1 = len2;
    return getStringFromWasm0(ptr2, len2);
  } finally {
    wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
  }
}

/**
 * Validate standalone movetext against an externally supplied tournament
 * result and return the structured game/diagnostics as JSON.
 * @param {string} input
 * @param {string} expected_result
 * @returns {string}
 */
export function pgn_validate_movetext_for_result_json(input, expected_result) {
  let deferred4_0;
  let deferred4_1;
  try {
    let ptr0, len0, ptr1, len1;
    try {
      ptr0 = passStringToWasm0(
        input,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        expected_result,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.pgn_validate_movetext_for_result_json(
      ptr0,
      len0,
      ptr1,
      len1
    );
    var ptr3 = ret[0];
    var len3 = ret[1];
    if (ret[3]) {
      ptr3 = 0;
      len3 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred4_0 = ptr3;
    deferred4_1 = len3;
    return getStringFromWasm0(ptr3, len3);
  } finally {
    wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
  }
}

/**
 * Validate one standalone movetext fragment and return its structured game,
 * diagnostics, and canonical annotation-preserving text as JSON.
 * @param {string} input
 * @returns {string}
 */
export function pgn_validate_movetext_json(input) {
  let deferred3_0;
  let deferred3_1;
  try {
    const ptr0 = passStringToWasm0(
      input,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.pgn_validate_movetext_json(ptr0, len0);
    var ptr2 = ret[0];
    var len2 = ret[1];
    if (ret[3]) {
      ptr2 = 0;
      len2 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred3_0 = ptr2;
    deferred3_1 = len2;
    return getStringFromWasm0(ptr2, len2);
  } finally {
    wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
  }
}

/**
 * Generate round-specific professional print layouts.
 * `kind`: pairing-sheet | result-slips.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} kind
 * @param {number} round
 * @returns {string}
 */
export function print_layout_json(meta_json, players_json, kind, round) {
  let deferred6_0;
  let deferred6_1;
  try {
    const val4 = +round;
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        kind,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.print_layout_json(
      ptr0,
      len0,
      ptr1,
      len1,
      ptr2,
      len2,
      val4
    );
    var ptr5 = ret[0];
    var len5 = ret[1];
    if (ret[3]) {
      ptr5 = 0;
      len5 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred6_0 = ptr5;
    deferred6_1 = len5;
    return getStringFromWasm0(ptr5, len5);
  } finally {
    wasm.__wbindgen_free(deferred6_0, deferred6_1, 1);
  }
}

/**
 * Apply a structured print template to generated report HTML. The template
 * controls page setup, typography, headers/footers, metadata rows, column
 * visibility/order, and pagination behavior without accepting arbitrary CSS.
 * @param {string} html
 * @param {string} template_json
 * @param {string} context_json
 * @returns {string}
 */
export function print_template_apply_json(html, template_json, context_json) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        html,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        template_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        context_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.print_template_apply_json(
      ptr0,
      len0,
      ptr1,
      len1,
      ptr2,
      len2
    );
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Return the standard print-template document as JSON. It preserves the
 * existing generated report layout and acts as the migration/default template.
 * @returns {string}
 */
export function print_template_default_json() {
  let deferred2_0;
  let deferred2_1;
  try {
    const ret = wasm.print_template_default_json();
    var ptr1 = ret[0];
    var len1 = ret[1];
    if (ret[3]) {
      ptr1 = 0;
      len1 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred2_0 = ptr1;
    deferred2_1 = len1;
    return getStringFromWasm0(ptr1, len1);
  } finally {
    wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
  }
}

/**
 * Validate a structured print template and return `{ valid, errors }` JSON.
 * @param {string} template_json
 * @returns {string}
 */
export function print_template_validate_json(template_json) {
  let deferred3_0;
  let deferred3_1;
  try {
    const ptr0 = passStringToWasm0(
      template_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.print_template_validate_json(ptr0, len0);
    var ptr2 = ret[0];
    var len2 = ret[1];
    if (ret[3]) {
      ptr2 = 0;
      len2 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred3_0 = ptr2;
    deferred3_1 = len2;
    return getStringFromWasm0(ptr2, len2);
  } finally {
    wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
  }
}

/**
 * Allocate configured prizes and return the complete structured allocation
 * and audit document as JSON.
 * @param {string} meta_json
 * @param {string} players_json
 * @returns {string}
 */
export function prize_allocation_json(meta_json, players_json) {
  let deferred4_0;
  let deferred4_1;
  try {
    let ptr0, len0, ptr1, len1;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.prize_allocation_json(ptr0, len0, ptr1, len1);
    var ptr3 = ret[0];
    var len3 = ret[1];
    if (ret[3]) {
      ptr3 = 0;
      len3 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred4_0 = ptr3;
    deferred4_1 = len3;
    return getStringFromWasm0(ptr3, len3);
  } finally {
    wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
  }
}

/**
 * Generate a print-friendly report. `kind`: text | html | excel | dwz.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} kind
 * @returns {string}
 */
export function report_json(meta_json, players_json, kind) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        kind,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.report_json(ptr0, len0, ptr1, len1, ptr2, len2);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Resolve one slot to a player index (into the `players` array) or null
 * while its feeders are incomplete. `slot_json` is a Slot object as
 * produced by `schedule_json`; `format`/`players_json`/`opts_json` must
 * match the schedule the slot came from.
 * @param {string} slot_json
 * @param {string} format
 * @param {string} players_json
 * @param {string} opts_json
 * @returns {string}
 */
export function resolve_slot_json(slot_json, format, players_json, opts_json) {
  let deferred6_0;
  let deferred6_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3;
    try {
      ptr0 = passStringToWasm0(
        slot_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        format,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
      ptr3 = passStringToWasm0(
        opts_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len3 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr3) {
        wasm.__wbindgen_free(ptr3, len3 * 1, 1);
      }
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.resolve_slot_json(
      ptr0,
      len0,
      ptr1,
      len1,
      ptr2,
      len2,
      ptr3,
      len3
    );
    var ptr5 = ret[0];
    var len5 = ret[1];
    if (ret[3]) {
      ptr5 = 0;
      len5 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred6_0 = ptr5;
    deferred6_1 = len5;
    return getStringFromWasm0(ptr5, len5);
  } finally {
    wasm.__wbindgen_free(deferred6_0, deferred6_1, 1);
  }
}

/**
 * Full round-robin schedule (circle method).
 * Output: JSON array of Pairing for rounds 1..=rounds.
 * @param {string} players_json
 * @param {number} rounds
 * @returns {string}
 */
export function round_robin_json(players_json, rounds) {
  let deferred4_0;
  let deferred4_1;
  try {
    const val2 = +rounds;
    const ptr0 = passStringToWasm0(
      players_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.round_robin_json(ptr0, len0, val2);
    var ptr3 = ret[0];
    var len3 = ret[1];
    if (ret[3]) {
      ptr3 = 0;
      len3 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred4_0 = ptr3;
    deferred4_1 = len3;
    return getStringFromWasm0(ptr3, len3);
  } finally {
    wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
  }
}

/**
 * Full planned schedule for any format.
 * `format`: swiss | round_robin | single_elimination | double_elimination |
 * group_stage | double_round_robin. `opts_json`: ScheduleOpts { rounds, groups,
 * third_place, legs, current_round }.
 * Output: Schedule { rounds: [{round, bracket?, pairs: [{white, black?,
 * bye, third_place?, group?}]}], groups: [{name, members}] } where slots
 * are {kind:"player",index} | {kind:"winner",round,index} |
 * {kind:"loser",round,index} | {kind:"group_top",group,rank}.
 * @param {string} format
 * @param {string} players_json
 * @param {string} opts_json
 * @returns {string}
 */
export function schedule_json(format, players_json, opts_json) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        format,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        opts_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.schedule_json(ptr0, len0, ptr1, len1, ptr2, len2);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Standings using a caller-selected tie-break sequence. `tiebreaks_json` is a
 * JSON array of snake_case TiebreakKey strings; an empty array uses defaults.
 * @param {string} players_json
 * @param {string} tiebreaks_json
 * @returns {string}
 */
export function standings_config_json(players_json, tiebreaks_json) {
  let deferred4_0;
  let deferred4_1;
  try {
    let ptr0, len0, ptr1, len1;
    try {
      ptr0 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        tiebreaks_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.standings_config_json(ptr0, len0, ptr1, len1);
    var ptr3 = ret[0];
    var len3 = ret[1];
    if (ret[3]) {
      ptr3 = 0;
      len3 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred4_0 = ptr3;
    deferred4_1 = len3;
    return getStringFromWasm0(ptr3, len3);
  } finally {
    wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
  }
}

/**
 * Standings with an explicit tie-break regulation context (pairing scheme,
 * unplayed-round policy, withdrawal semantics, scheduled rounds, and scoring
 * scale). `context_json` may be empty for the default FIDE individual Swiss
 * rules.
 * @param {string} players_json
 * @param {string} tiebreaks_json
 * @param {string} context_json
 * @returns {string}
 */
export function standings_context_json(
  players_json,
  tiebreaks_json,
  context_json
) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        tiebreaks_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        context_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.standings_context_json(ptr0, len0, ptr1, len1, ptr2, len2);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Standings with Buchholz / Sonneborn-Berger / average / progress tiebreaks
 * plus played/won/drawn/lost. Output: JSON array of Standing sorted by rank.
 * @param {string} players_json
 * @returns {string}
 */
export function standings_json(players_json) {
  let deferred3_0;
  let deferred3_1;
  try {
    const ptr0 = passStringToWasm0(
      players_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.standings_json(ptr0, len0);
    var ptr2 = ret[0];
    var len2 = ret[1];
    if (ret[3]) {
      ptr2 = 0;
      len2 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred3_0 = ptr2;
    deferred3_1 = len2;
    return getStringFromWasm0(ptr2, len2);
  } finally {
    wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
  }
}

/**
 * Generate documented Swiss-Manager XML interchange data.
 * `kind`: players | results.
 * @param {string} players_json
 * @param {string} kind
 * @returns {string}
 */
export function swiss_manager_xml_json(players_json, kind) {
  let deferred4_0;
  let deferred4_1;
  try {
    let ptr0, len0, ptr1, len1;
    try {
      ptr0 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        kind,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.swiss_manager_xml_json(ptr0, len0, ptr1, len1);
    var ptr3 = ret[0];
    var len3 = ret[1];
    if (ret[3]) {
      ptr3 = 0;
      len3 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred4_0 = ptr3;
    deferred4_1 = len3;
    return getStringFromWasm0(ptr3, len3);
  } finally {
    wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
  }
}

/**
 * Materialize independent board-level players and individual game histories
 * from structured team rosters/results. Output is a TournamentPlayer array
 * suitable for federation rating exports and board-performance calculations.
 * @param {string} players_json
 * @returns {string}
 */
export function team_board_level_players_json(players_json) {
  let deferred3_0;
  let deferred3_1;
  try {
    const ptr0 = passStringToWasm0(
      players_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.team_board_level_players_json(ptr0, len0);
    var ptr2 = ret[0];
    var len2 = ret[1];
    if (ret[3]) {
      ptr2 = 0;
      len2 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred3_0 = ptr2;
    deferred3_1 = len2;
    return getStringFromWasm0(ptr2, len2);
  } finally {
    wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
  }
}

/**
 * Validate one structured color-accurate team-match sheet. Inputs are the
 * first/white-on-board-one team Player object, second team Player object, and
 * a TeamBoardGame array. Output is a JSON array of validation problems.
 * @param {string} first_player_json
 * @param {string} second_player_json
 * @param {string} boards_json
 * @param {number | null | undefined} board_count
 * @param {boolean} enforce_board_order
 * @param {number | null} [expected_first_points]
 * @param {number | null} [expected_second_points]
 * @returns {string}
 */
export function team_board_match_validate_json(
  first_player_json,
  second_player_json,
  boards_json,
  board_count,
  enforce_board_order,
  expected_first_points,
  expected_second_points
) {
  let deferred9_0;
  let deferred9_1;
  try {
    const val4 = +(isLikeNone(board_count)
      ? Number.MAX_SAFE_INTEGER
      : board_count >>> 0);
    const val5 = +enforce_board_order;
    const val6 = +(isLikeNone(expected_first_points)
      ? 0
      : expected_first_points);
    const val7 = +(isLikeNone(expected_second_points)
      ? 0
      : expected_second_points);
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        first_player_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        second_player_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        boards_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.team_board_match_validate_json(
      ptr0,
      len0,
      ptr1,
      len1,
      ptr2,
      len2,
      val4,
      val5,
      !isLikeNone(expected_first_points),
      val6,
      !isLikeNone(expected_second_points),
      val7
    );
    var ptr8 = ret[0];
    var len8 = ret[1];
    if (ret[3]) {
      ptr8 = 0;
      len8 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred9_0 = ptr8;
    deferred9_1 = len8;
    return getStringFromWasm0(ptr8, len8);
  } finally {
    wasm.__wbindgen_free(deferred9_0, deferred9_1, 1);
  }
}

/**
 * Calculate aggregate first/second team points from color-accurate board
 * games using alternating team colors down the match sheet.
 * @param {string} boards_json
 * @returns {string}
 */
export function team_board_totals_json(boards_json) {
  let deferred3_0;
  let deferred3_1;
  try {
    const ptr0 = passStringToWasm0(
      boards_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.team_board_totals_json(ptr0, len0);
    var ptr2 = ret[0];
    var len2 = ret[1];
    if (ret[3]) {
      ptr2 = 0;
      len2 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred3_0 = ptr2;
    deferred3_1 = len2;
    return getStringFromWasm0(ptr2, len2);
  } finally {
    wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
  }
}

/**
 * Validate structured team rosters in a TournamentPlayer array. Returns a
 * JSON array of human-readable problems; an empty array means validation passed.
 * @param {string} players_json
 * @param {number | null | undefined} board_count
 * @param {boolean} enforce_board_order
 * @returns {string}
 */
export function team_rosters_validate_json(
  players_json,
  board_count,
  enforce_board_order
) {
  let deferred5_0;
  let deferred5_1;
  try {
    const val2 = +(isLikeNone(board_count)
      ? Number.MAX_SAFE_INTEGER
      : board_count >>> 0);
    const val3 = +enforce_board_order;
    const ptr0 = passStringToWasm0(
      players_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.team_rosters_validate_json(ptr0, len0, val2, val3);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}

/**
 * Serialize players and tournament metadata as FIDE TRF16 fixed-width text.
 * @param {string} meta_json
 * @param {string} players_json
 * @returns {string}
 */
export function trf16_json(meta_json, players_json) {
  let deferred4_0;
  let deferred4_1;
  try {
    let ptr0, len0, ptr1, len1;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.trf16_json(ptr0, len0, ptr1, len1);
    var ptr3 = ret[0];
    var len3 = ret[1];
    if (ret[3]) {
      ptr3 = 0;
      len3 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred4_0 = ptr3;
    deferred4_1 = len3;
    return getStringFromWasm0(ptr3, len3);
  } finally {
    wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
  }
}

/**
 * Validate and generate a ZIP archive containing the three US Chess draft-2C
 * DBF upload files. The returned byte array is binary ZIP data.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} options_json
 * @returns {Uint8Array}
 */
export function uscf_report_zip(meta_json, players_json, options_json) {
  let ptr0, len0, ptr1, len1, ptr2, len2;
  try {
    ptr0 = passStringToWasm0(
      meta_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    len0 = WASM_VECTOR_LEN;
    ptr1 = passStringToWasm0(
      players_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    len1 = WASM_VECTOR_LEN;
    ptr2 = passStringToWasm0(
      options_json,
      wasm.__wbindgen_malloc,
      wasm.__wbindgen_realloc
    );
    len2 = WASM_VECTOR_LEN;
  } catch (e) {
    if (ptr2) {
      wasm.__wbindgen_free(ptr2, len2 * 1, 1);
    }
    if (ptr1) {
      wasm.__wbindgen_free(ptr1, len1 * 1, 1);
    }
    if (ptr0) {
      wasm.__wbindgen_free(ptr0, len0 * 1, 1);
    }
    throw e;
  }
  const ret = wasm.uscf_report_zip(ptr0, len0, ptr1, len1, ptr2, len2);
  if (ret[3]) {
    throw takeFromExternrefTable0(ret[2]);
  }
  var v4 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
  wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
  return v4;
}

/**
 * Validate USCF export data and return a JSON array of local validation errors.
 * @param {string} meta_json
 * @param {string} players_json
 * @param {string} options_json
 * @returns {string}
 */
export function uscf_validate_json(meta_json, players_json, options_json) {
  let deferred5_0;
  let deferred5_1;
  try {
    let ptr0, len0, ptr1, len1, ptr2, len2;
    try {
      ptr0 = passStringToWasm0(
        meta_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len0 = WASM_VECTOR_LEN;
      ptr1 = passStringToWasm0(
        players_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len1 = WASM_VECTOR_LEN;
      ptr2 = passStringToWasm0(
        options_json,
        wasm.__wbindgen_malloc,
        wasm.__wbindgen_realloc
      );
      len2 = WASM_VECTOR_LEN;
    } catch (e) {
      if (ptr2) {
        wasm.__wbindgen_free(ptr2, len2 * 1, 1);
      }
      if (ptr1) {
        wasm.__wbindgen_free(ptr1, len1 * 1, 1);
      }
      if (ptr0) {
        wasm.__wbindgen_free(ptr0, len0 * 1, 1);
      }
      throw e;
    }
    const ret = wasm.uscf_validate_json(ptr0, len0, ptr1, len1, ptr2, len2);
    var ptr4 = ret[0];
    var len4 = ret[1];
    if (ret[3]) {
      ptr4 = 0;
      len4 = 0;
      throw takeFromExternrefTable0(ret[2]);
    }
    deferred5_0 = ptr4;
    deferred5_1 = len4;
    return getStringFromWasm0(ptr4, len4);
  } finally {
    wasm.__wbindgen_free(deferred5_0, deferred5_1, 1);
  }
}
function __wbg_get_imports() {
  const import0 = {
    __proto__: null,
    __wbindgen_generic_0000000000000001: function (arg0, arg1) {
      // Cast intrinsic for `Ref(String) -> Externref`.
      const ret = getStringFromWasm0(arg0, arg1);
      return ret;
    },
    __wbindgen_init_externref_table: function () {
      const table = wasm.__wbindgen_externrefs;
      table.set(0, undefined);
      table.set(1024, undefined);
      table.set(1025, null);
      table.set(1026, true);
      table.set(1027, false);
    }
  };
  return {
    __proto__: null,
    './swiss_wasm_bg.js': import0
  };
}

function getArrayU8FromWasm0(ptr, len) {
  ptr = ptr >>> 0;
  return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

function getStringFromWasm0(ptr, len) {
  ptr = ptr >>> 0;
  return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
  if (
    cachedUint8ArrayMemory0 === null ||
    cachedUint8ArrayMemory0.byteLength === 0
  ) {
    cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
  }
  return cachedUint8ArrayMemory0;
}

function isLikeNone(x) {
  return x === undefined || x === null;
}

function passStringToWasm0(arg, malloc, realloc) {
  if (realloc === undefined) {
    const buf = cachedTextEncoder.encode(arg);
    const ptr = malloc(buf.length, 1) >>> 0;
    getUint8ArrayMemory0()
      .subarray(ptr, ptr + buf.length)
      .set(buf);
    WASM_VECTOR_LEN = buf.length;
    return ptr;
  }

  let len = arg.length;
  let ptr = malloc(len, 1) >>> 0;

  const mem = getUint8ArrayMemory0();

  let offset = 0;

  for (; offset < len; offset++) {
    const code = arg.charCodeAt(offset);
    if (code > 0x7f) break;
    mem[ptr + offset] = code;
  }
  if (offset !== len) {
    if (offset !== 0) {
      arg = arg.slice(offset);
    }
    ptr = realloc(ptr, len, (len = offset + arg.length * 3), 1) >>> 0;
    const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
    const ret = cachedTextEncoder.encodeInto(arg, view);

    offset += ret.written;
    ptr = realloc(ptr, len, offset, 1) >>> 0;
  }

  WASM_VECTOR_LEN = offset;
  return ptr;
}

function takeFromExternrefTable0(idx) {
  const value = wasm.__wbindgen_externrefs.get(idx);
  wasm.__externref_table_dealloc(idx);
  return value;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(bytes) {
  numBytesDecoded += bytes.length;
  if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
    cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
    cachedTextDecoder.decode();
    numBytesDecoded = bytes.length;
  }
  return cachedTextDecoder.decode(bytes);
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
  cachedTextEncoder.encodeInto = function (arg, view) {
    const buf = cachedTextEncoder.encode(arg);
    view.set(buf);
    return {
      read: arg.length,
      written: buf.length
    };
  };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
  wasmInstance = instance;
  wasm = instance.exports;
  wasmModule = module;
  cachedUint8ArrayMemory0 = null;
  wasm.__wbindgen_start();
  return wasm;
}

async function __wbg_load(module, imports) {
  if (typeof Response === 'function' && module instanceof Response) {
    if (!module.ok) {
      throw new Error(
        `failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`
      );
    }

    if (typeof WebAssembly.instantiateStreaming === 'function') {
      try {
        return await WebAssembly.instantiateStreaming(module, imports);
      } catch (e) {
        const validResponse = expectedResponseType(module.type);

        if (
          validResponse &&
          module.headers.get('Content-Type') !== 'application/wasm'
        ) {
          console.warn(
            '`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n',
            e
          );
        } else {
          throw e;
        }
      }
    }

    const bytes = await module.arrayBuffer();
    return await WebAssembly.instantiate(bytes, imports);
  } else {
    const instance = await WebAssembly.instantiate(module, imports);

    if (instance instanceof WebAssembly.Instance) {
      return { instance, module };
    } else {
      return instance;
    }
  }

  function expectedResponseType(type) {
    switch (type) {
      case 'basic':
      case 'cors':
      case 'default':
        return true;
    }
    return false;
  }
}

function initSync(module) {
  if (wasm !== undefined) return wasm;

  if (module !== undefined) {
    if (Object.getPrototypeOf(module) === Object.prototype) {
      ({ module } = module);
    } else {
      console.warn(
        'using deprecated parameters for `initSync()`; pass a single object instead'
      );
    }
  }

  const imports = __wbg_get_imports();
  if (!(module instanceof WebAssembly.Module)) {
    module = new WebAssembly.Module(module);
  }
  const instance = new WebAssembly.Instance(module, imports);
  return __wbg_finalize_init(instance, module);
}

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
  if (wasm !== undefined) return wasm;
  if (__wbg_init_promise === undefined) {
    __wbg_init_promise = __wbg_init_once(module_or_path);
    __wbg_init_promise.catch(() => {
      __wbg_init_promise = undefined;
    });
  }
  return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {
  if (module_or_path !== undefined) {
    if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
      ({ module_or_path } = module_or_path);
    } else {
      console.warn(
        'using deprecated parameters for the initialization function; pass a single object instead'
      );
    }
  }

  if (module_or_path === undefined) {
    module_or_path = new URL('swiss_wasm_bg.wasm', import.meta.url);
  }
  const imports = __wbg_get_imports();

  if (
    typeof module_or_path === 'string' ||
    (typeof Request === 'function' && module_or_path instanceof Request) ||
    (typeof URL === 'function' && module_or_path instanceof URL)
  ) {
    module_or_path = fetch(module_or_path);
  }

  const { instance, module } = await __wbg_load(await module_or_path, imports);

  return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
