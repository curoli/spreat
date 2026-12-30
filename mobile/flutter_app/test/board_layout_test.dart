import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:spreat/engine.dart';
import 'package:spreat/main.dart';

void main() {
  testWidgets(
    'Largest Rust board and six player chips fit portrait and landscape',
    (tester) async {
      final snapshot = jsonDecode(
        File('test/fixtures/radius7_six_players.json').readAsStringSync(),
      ) as Json;
      final key = GlobalKey();
      // Optional, real fonts for a human-readable test-renderer preview.
      final font = Platform.environment['SPREAT_WIDGET_FONT'];
      final icons = Platform.environment['SPREAT_WIDGET_ICON_FONT'];
      if (font != null && icons != null) {
        await tester.runAsync(() async {
          final textLoader = FontLoader('SpreatPreview')
            ..addFont(
              Future.value(ByteData.sublistView(File(font).readAsBytesSync())),
            );
          final iconLoader = FontLoader('MaterialIcons')
            ..addFont(
              Future.value(ByteData.sublistView(File(icons).readAsBytesSync())),
            );
          await textLoader.load();
          await iconLoader.load();
        });
      }
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetDevicePixelRatio);
      addTearDown(tester.view.resetPhysicalSize);
      for (final size in [const Size(360, 800), const Size(800, 360)]) {
        tester.view.physicalSize = size;
        await tester.pumpWidget(
          RepaintBoundary(
            key: key,
            child: MaterialApp(
              debugShowCheckedModeBanner: false,
              theme: ThemeData(
                colorScheme: ColorScheme.fromSeed(seedColor: Colors.indigo),
                useMaterial3: true,
                fontFamily: font == null ? null : 'SpreatPreview',
              ),
              home: GameScreen(
                radius: 7,
                controllers: List.filled(6, 0),
                engine: (_) async => snapshot,
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.byType(BoardView), findsOneWidget);
        expect(find.byType(ClipPath), findsNWidgets(169));
        final board = tester.getRect(find.byType(BoardView));
        for (final element in find.byType(ClipPath).evaluate()) {
          final rect = tester.getRect(find.byWidget(element.widget));
          expect(rect.left, greaterThanOrEqualTo(board.left - 1));
          expect(rect.right, lessThanOrEqualTo(board.right + 1));
          expect(rect.top, greaterThanOrEqualTo(board.top - 1));
          expect(rect.bottom, lessThanOrEqualTo(board.bottom + 1));
        }
        expect(tester.takeException(), isNull);
        final screenshot = Platform.environment['SPREAT_WIDGET_SCREENSHOT'];
        if (screenshot != null && size.height > size.width) {
          await tester.runAsync(() async {
            final boundary =
                key.currentContext!.findRenderObject()!
                    as RenderRepaintBoundary;
            final image = await boundary.toImage(pixelRatio: 2);
            final bytes = await image.toByteData(
              format: ui.ImageByteFormat.png,
            );
            await File(screenshot).writeAsBytes(bytes!.buffer.asUint8List());
            image.dispose();
          });
        }
      }
    },
  );
}
