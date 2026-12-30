import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:spreat/main.dart';

void main() {
  testWidgets('Setup offers radius, player count and computer difficulty', (
    tester,
  ) async {
    await tester.pumpWidget(
      SpreatApp(engine: (_) async => throw StateError('not called')),
    );
    expect(find.text('Board radius'), findsOneWidget);
    expect(find.text('Players'), findsOneWidget);
    expect(find.text('Computer · Medium'), findsOneWidget);
    expect(find.widgetWithText(FilledButton, 'Start game'), findsOneWidget);
  });
}
