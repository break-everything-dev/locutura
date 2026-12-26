import ctypes, os
lib = ctypes.CDLL(os.path.abspath('onnxruntime.dll'))
lib.OrtGetApiBase.restype = ctypes.POINTER(ctypes.c_void_p * 2)
base = lib.OrtGetApiBase().contents
api = ctypes.CFUNCTYPE(ctypes.c_void_p, ctypes.c_uint32)(base[0])(20)
table = ctypes.cast(api, ctypes.POINTER(ctypes.c_void_p))
env = ctypes.c_void_p()
# CreateStatus, GetErrorCode, GetErrorMessage, CreateEnv
create = ctypes.CFUNCTYPE(ctypes.c_void_p, ctypes.c_int, ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p))(table[3])
print('status', create(3, b'lab', ctypes.byref(env)), 'env', bool(env.value))
