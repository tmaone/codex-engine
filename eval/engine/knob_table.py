import json
d = json.load(open('/Users/mds/codex-engine/docs/2-research/data/program-surface/KNOB-turnbench.json'))
for name, r in d['runs'].items():
    if 'error' in r and 'knobs' not in r:
        print(name, 'ERROR', r); continue
    k = r['knobs']
    tag = []
    for kk in ['flash_attn', 'type_k', 'type_v', 'n_batch', 'n_ubatch', 'n_threads', 'n_ctx', 'use_mmap', 'use_mlock', 'n_gpu_layers', 'n_rs_seq']:
        v = k.get(kk)
        if kk == 'flash_attn' and v == 'auto': continue
        if kk in ('type_k', 'type_v') and v == 'f16': continue
        if kk == 'n_batch' and v == 4096: continue
        if kk in ('n_ubatch', 'n_rs_seq') and v == 0: continue
        if kk == 'n_threads' and v == 4: continue
        if kk == 'n_ctx' and v == 8192: continue
        if kk == 'use_mmap' and v is True: continue
        if kk == 'use_mlock' and v is False: continue
        if kk == 'n_gpu_layers' and v == 999: continue
        tag.append(f'{kk}={v}')
    print(f"{name:18s} {' '.join(tag):45s} pp={r['prompt_tps_median']:>8} gen={r['gen_tps_median']:>6} "
          f"prefill={r['prefill_ms_median']:>8} gen_ms={r['gen_ms_median']:>7} total={r['total_ms_median']:>8} "
          f"load={r['load_ms']:>6} rssL={r['rss_after_load_mib']:>6} rssT={r['rss_after_turn_mib']:>6} "
          f"same={r.get('same_text_cases')}/{r['n_ok']} restore={r['restore_ms_median']} ctxc={r['ctx_create_ms_median']} "
          f"sufpre={r['suffix_prefill_ms_median']} prepre={r['prefix_prefill_ms'] and round(r['prefix_prefill_ms'])} "
          f"st={r['state_bytes']} stsave={r['state_save_ms'] and round(r['state_save_ms'])} err={r['seq_rm_error']}")
