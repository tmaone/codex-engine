
import onnxruntime as ort, sys
for p in sys.argv[1:]:
    so = ort.SessionOptions(); so.log_severity_level=3; so.intra_op_num_threads=2
    s = ort.InferenceSession(p, sess_options=so, providers=["CPUExecutionProvider"])
    print("==", p)
    for i in s.get_inputs(): print("  in ", i.name, i.type, i.shape)
    for o in s.get_outputs(): print("  out", o.name, o.type, o.shape)
    del s
