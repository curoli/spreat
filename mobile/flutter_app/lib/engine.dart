import 'dart:convert';
import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart';
import 'package:flutter/foundation.dart';

typedef Json = Map<String, dynamic>;
typedef EngineCall = Future<Json> Function(Json request);

/// The only game logic lives in the Rust library. Each stateless request is
/// executed on a background isolate so even strong searches don't block UI.
Future<Json> nativeEngine(Json request) => compute(_request, request);
Json _request(Json request) {
  final library = Platform.isAndroid
      ? DynamicLibrary.open('libspreat_mobile.so')
      : Platform.isIOS
      ? DynamicLibrary.process()
      : DynamicLibrary.open(
          Platform.environment['SPREAT_NATIVE_LIBRARY'] ??
              'libspreat_mobile.so',
        );
  final call = library
      .lookupFunction<
        Pointer<Utf8> Function(Pointer<Utf8>),
        Pointer<Utf8> Function(Pointer<Utf8>)
      >('spreat_request');
  final free = library
      .lookupFunction<
        Void Function(Pointer<Utf8>),
        void Function(Pointer<Utf8>)
      >('spreat_free');
  final input = jsonEncode(request).toNativeUtf8();
  Pointer<Utf8> result = nullptr;
  try {
    result = call(input);
    if (result == nullptr) throw StateError('No response from Rust');
    final decoded = jsonDecode(result.toDartString()) as Json;
    if (decoded.containsKey('error')) {
      throw StateError(decoded['error'] as String);
    }
    return decoded;
  } finally {
    if (result != nullptr) free(result);
    malloc.free(input);
  }
}
