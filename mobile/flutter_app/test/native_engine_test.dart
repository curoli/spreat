import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:spreat/engine.dart';

void main() {
  test(
    'Dart native FFI runs Rust AI and returns FIFO frame deltas',
    () async {
      var result = await nativeEngine({
        'kind': 'new',
        'radius': 3,
        'players': 2,
      });
      var position = result['position'] as Json;
      expect((position['cells'] as List).length, 37);
      var reachedExplosion = false;
      for (var turn = 0; turn < 100; turn++) {
        if (position['winner'] != null) break;
        result = await nativeEngine({
          'kind': 'choose',
          'position': position,
          'difficulty': 0,
        });
        final field = result['field'] as int;
        expect(position['legal'], contains(field));
        result = await nativeEngine({
          'kind': 'play',
          'position': position,
          'field': field,
        });
        final frames = result['frames'] as List;
        final cells = List<dynamic>.from(position['cells'] as List);
        for (final frame in frames) {
          for (final change in frame['changes'] as List) {
            cells[change['field'] as int] = change['cell'];
          }
        }
        position = result['position'] as Json;
        expect(cells, position['cells']);
        reachedExplosion |= frames.length > 1;
        if (reachedExplosion) break;
      }
      expect(reachedExplosion, isTrue);
    },
    skip: Platform.environment['SPREAT_NATIVE_LIBRARY'] == null
        ? 'Set SPREAT_NATIVE_LIBRARY to a host build of the native Rust library'
        : false,
  );
}
