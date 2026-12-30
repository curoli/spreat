import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'engine.dart';

void main() => runApp(const SpreatApp());

const playerColors = [
  Colors.yellow,
  Colors.blue,
  Colors.red,
  Colors.green,
  Colors.orange,
  Color(0xffff1493),
];
const playerNames = ['Yellow', 'Blue', 'Red', 'Green', 'Orange', 'Pink'];
const controllerNames = [
  'Human',
  'Computer · Weak',
  'Computer · Medium',
  'Computer · Strong',
];

class SpreatApp extends StatelessWidget {
  const SpreatApp({super.key, this.engine = nativeEngine});
  final EngineCall engine;
  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'Spreat',
    theme: ThemeData(
      colorScheme: ColorScheme.fromSeed(
        seedColor: Colors.indigo,
        brightness: Brightness.light,
      ),
      useMaterial3: true,
    ),
    home: SetupScreen(engine: engine),
  );
}

class SetupScreen extends StatefulWidget {
  const SetupScreen({super.key, required this.engine});
  final EngineCall engine;
  @override
  State<SetupScreen> createState() => _SetupScreenState();
}

class _SetupScreenState extends State<SetupScreen> {
  int radius = 3, players = 2;
  final controllers = [0, 2, 0, 0, 0, 0];
  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: const Text('Spreat')),
    body: SafeArea(
      child: ListView(
        padding: const EdgeInsets.all(20),
        children: [
          Text('New game', style: Theme.of(context).textTheme.headlineMedium),
          const Text('Build chain reactions and capture all opposing atoms.'),
          const SizedBox(height: 24),
          DropdownButtonFormField<int>(
            initialValue: radius,
            decoration: const InputDecoration(labelText: 'Board radius'),
            items: [
              for (var r = 3; r <= 7; r++)
                DropdownMenuItem(value: r, child: Text('$r')),
            ],
            onChanged: (v) => setState(() => radius = v!),
          ),
          const SizedBox(height: 12),
          DropdownButtonFormField<int>(
            initialValue: players,
            decoration: const InputDecoration(labelText: 'Players'),
            items: [
              for (var p = 2; p <= 6; p++)
                DropdownMenuItem(value: p, child: Text('$p')),
            ],
            onChanged: (v) => setState(() => players = v!),
          ),
          const SizedBox(height: 12),
          for (var p = 0; p < players; p++)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 5),
              child: Row(
                children: [
                  CircleAvatar(backgroundColor: playerColors[p], radius: 11),
                  const SizedBox(width: 8),
                  Expanded(
                    child: DropdownButtonFormField<int>(
                      initialValue: controllers[p],
                      decoration: InputDecoration(labelText: playerNames[p]),
                      items: List.generate(
                        controllerNames.length,
                        (i) => DropdownMenuItem(
                          value: i,
                          child: Text(controllerNames[i]),
                        ),
                      ),
                      onChanged: (v) => setState(() => controllers[p] = v!),
                    ),
                  ),
                ],
              ),
            ),
          const SizedBox(height: 24),
          FilledButton.icon(
            icon: const Icon(Icons.play_arrow),
            label: const Text('Start game'),
            onPressed: () {
              Navigator.of(context).push(
                MaterialPageRoute<void>(
                  builder: (_) => GameScreen(
                    radius: radius,
                    controllers: List<int>.of(controllers.take(players)),
                    engine: widget.engine,
                  ),
                ),
              );
            },
          ),
        ],
      ),
    ),
  );
}

class GameScreen extends StatefulWidget {
  const GameScreen({
    super.key,
    required this.radius,
    required this.controllers,
    required this.engine,
  });
  final int radius;
  final List<int> controllers;
  final EngineCall engine;
  @override
  State<GameScreen> createState() => _GameScreenState();
}

class _GameScreenState extends State<GameScreen> {
  Json? position;
  List<Json> display = [];
  int? flash;
  bool busy = true, paused = false;
  String? error;
  bool get computerTurn =>
      position != null && widget.controllers[position!['current'] as int] > 0;
  bool get ended => position?['winner'] != null;
  @override
  void initState() {
    super.initState();
    unawaited(_newGame());
  }

  Future<void> _newGame() async {
    try {
      final reply = await widget.engine({
        'kind': 'new',
        'radius': widget.radius,
        'players': widget.controllers.length,
      });
      if (!mounted) return;
      _finish(reply['position'] as Json);
      _schedule();
    } catch (e) {
      _fail(e);
    }
  }

  void _finish(Json p) => setState(() {
    position = p;
    display = List<Json>.from(p['cells'] as List);
    flash = null;
    busy = false;
    error = null;
  });
  void _fail(Object e) {
    if (mounted) {
      setState(() {
        busy = false;
        error = 'Unable to continue: $e';
      });
    }
  }

  void _schedule() {
    if (!mounted || paused || busy || ended || !computerTurn || error != null) {
      return;
    }
    unawaited(_computer());
  }

  Future<void> _computer() async {
    setState(() => busy = true);
    try {
      await Future<void>.delayed(const Duration(milliseconds: 220));
      if (!mounted) return;
      if (paused) {
        setState(() => busy = false);
        return;
      }
      final reply = await widget.engine({
        'kind': 'choose',
        'position': position,
        'difficulty': widget.controllers[position!['current'] as int] - 1,
      });
      if (!mounted) return;
      if (paused) {
        setState(() => busy = false);
        return;
      }
      final field = reply['field'];
      if (field is! int) throw StateError('Computer has no legal move');
      await _play(field);
    } catch (e) {
      _fail(e);
    }
  }

  Future<void> _play(int field) async {
    // Only the Rust core commits actual moves and supplies ordered frame deltas.
    setState(() => busy = true);
    try {
      final result = await widget.engine({
        'kind': 'play',
        'position': position,
        'field': field,
      });
      if (!mounted) return;
      for (final frame in result['frames'] as List) {
        if (!mounted) return;
        setState(() {
          flash = frame['source'] as int;
          for (final change in frame['changes'] as List) {
            display[change['field'] as int] = change['cell'] as Json;
          }
        });
        await Future<void>.delayed(const Duration(milliseconds: 130));
      }
      if (!mounted) return;
      _finish(result['position'] as Json);
      _schedule();
    } catch (e) {
      _fail(e);
    }
  }

  void _tap(int field) {
    if (busy ||
        ended ||
        computerTurn ||
        error != null ||
        !(position!['legal'] as List).contains(field)) {
      return;
    }
    unawaited(_play(field));
  }

  String get status {
    if (position == null) return 'Starting game…';
    if (ended) return '${playerNames[position!['winner'] as int]} wins!';
    final name = playerNames[position!['current'] as int];
    if (busy) {
      return '$name ${computerTurn && flash == null ? 'is thinking…' : 'is playing…'}';
    }
    if (paused && computerTurn) return '$name · paused';
    return '$name to play';
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: const Text('Spreat'),
      actions: [
        IconButton(
          tooltip: paused
              ? 'Resume computer players'
              : 'Pause computer players',
          onPressed: () {
            setState(() => paused = !paused);
            _schedule();
          },
          icon: Icon(paused ? Icons.play_arrow : Icons.pause),
        ),
      ],
    ),
    body: SafeArea(
      child: Column(
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            child: Text(
              status,
              style: Theme.of(context).textTheme.titleLarge,
              textAlign: TextAlign.center,
            ),
          ),
          if (position != null)
            Wrap(
              spacing: 8,
              runSpacing: 4,
              children: [
                for (var i = 0; i < widget.controllers.length; i++)
                  Chip(
                    avatar: CircleAvatar(backgroundColor: playerColors[i]),
                    label: Text('${playerNames[i]}: ${position!['totals'][i]}'),
                  ),
              ],
            ),
          Expanded(
            child: error != null
                ? Center(
                    child: Padding(
                      padding: const EdgeInsets.all(24),
                      child: Text(error!),
                    ),
                  )
                : position == null
                ? const Center(child: CircularProgressIndicator())
                : BoardView(
                    radius: widget.radius,
                    coordinates: position!['coordinates'] as List,
                    degrees: position!['degrees'] as List,
                    cells: display,
                    flash: flash,
                    legal: !busy && !computerTurn && !ended
                        ? Set<int>.from(position!['legal'] as List)
                        : const {},
                    onTap: _tap,
                  ),
          ),
          Padding(
            padding: const EdgeInsets.all(12),
            child: Text(
              position == null
                  ? ''
                  : 'Move ${position!['moves']} · Tap an empty field or one of your own.',
            ),
          ),
        ],
      ),
    ),
  );
}

class BoardView extends StatelessWidget {
  const BoardView({
    super.key,
    required this.radius,
    required this.coordinates,
    required this.degrees,
    required this.cells,
    required this.flash,
    required this.legal,
    required this.onTap,
  });
  final int radius;
  final List coordinates, degrees;
  final List<Json> cells;
  final int? flash;
  final Set<int> legal;
  final ValueChanged<int> onTap;
  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (_, constraints) {
      final side =
          math.min(
            constraints.maxWidth / (math.sqrt(3) * (2 * radius + 1)),
            constraints.maxHeight / (3 * radius + 2),
          ) *
          .96;
      final middle = Offset(
        constraints.maxWidth / 2,
        constraints.maxHeight / 2,
      );
      return Stack(
        children: [
          for (var i = 0; i < cells.length; i++)
            Positioned(
              left:
                  middle.dx +
                  math.sqrt(3) *
                      side *
                      ((coordinates[i][0] as int) -
                          radius +
                          ((coordinates[i][1] as int) - radius) / 2) -
                  side,
              top:
                  middle.dy +
                  1.5 * side * ((coordinates[i][1] as int) - radius) -
                  side,
              width: side * 2,
              height: side * 2,
              child: Semantics(
                button: true,
                enabled: legal.contains(i),
                label:
                    'Field ${coordinates[i][0]}, ${coordinates[i][1]}, ${cells[i]['owner'] == null ? 'empty' : playerNames[cells[i]['owner'] as int]}, ${cells[i]['atoms']} of ${degrees[i]} atoms',
                child: ClipPath(
                  clipper: const HexClipper(),
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: legal.contains(i) ? () => onTap(i) : null,
                    child: CustomPaint(
                      painter: FieldPainter(
                        atoms: cells[i]['atoms'] as int,
                        owner: cells[i]['owner'] as int?,
                        degree: degrees[i] as int,
                        active: legal.contains(i),
                        flash: flash == i,
                      ),
                    ),
                  ),
                ),
              ),
            ),
        ],
      );
    },
  );
}

Path hexagon(Size size) {
  final path = Path();
  final center = Offset(size.width / 2, size.height / 2);
  for (var i = 0; i < 6; i++) {
    final a = (2 * i + 1) * math.pi / 6;
    final p = center + Offset(math.cos(a), math.sin(a)) * size.shortestSide / 2;
    if (i == 0) {
      path.moveTo(p.dx, p.dy);
    } else {
      path.lineTo(p.dx, p.dy);
    }
  }
  return path..close();
}

class HexClipper extends CustomClipper<Path> {
  const HexClipper();
  @override
  Path getClip(Size size) => hexagon(size);
  @override
  bool shouldReclip(HexClipper oldClipper) => false;
}

class FieldPainter extends CustomPainter {
  FieldPainter({
    required this.atoms,
    required this.owner,
    required this.degree,
    required this.active,
    required this.flash,
  });
  final int atoms, degree;
  final int? owner;
  final bool active, flash;
  @override
  void paint(Canvas canvas, Size size) {
    final p = hexagon(size);
    final c = Offset(size.width / 2, size.height / 2);
    final color = owner == null ? Colors.grey : playerColors[owner!];
    canvas.drawPath(
      p,
      Paint()
        ..color = color.withValues(
          alpha: owner == null
              ? .22
              : active
              ? .40
              : .25,
        ),
    );
    canvas.drawPath(
      p,
      Paint()
        ..color = flash || atoms >= degree ? Colors.deepOrange : Colors.white
        ..style = PaintingStyle.stroke
        ..strokeWidth = flash ? 3 : 1.2,
    );
    final dot = size.shortestSide * .095;
    if (atoms <= 7) {
      for (var i = 0; i < atoms; i++) {
        final a = 2 * math.pi * i / math.max(atoms, 1);
        final offset =
            c +
            Offset(math.cos(a), math.sin(a)) *
                (atoms == 1 ? 0 : size.shortestSide * .23);
        canvas.drawCircle(offset, dot, Paint()..color = color);
        canvas.drawCircle(
          offset,
          dot,
          Paint()
            ..color = Colors.black54
            ..style = PaintingStyle.stroke
            ..strokeWidth = .8,
        );
      }
    } else {
      final label = TextPainter(
        text: TextSpan(
          text: '$atoms',
          style: TextStyle(
            color: Colors.black87,
            fontSize: size.shortestSide * .4,
            fontWeight: FontWeight.bold,
          ),
        ),
        textDirection: TextDirection.ltr,
      )..layout();
      label.paint(canvas, c - Offset(label.width / 2, label.height / 2));
    }
  }

  @override
  bool shouldRepaint(FieldPainter oldDelegate) =>
      oldDelegate.atoms != atoms ||
      oldDelegate.owner != owner ||
      oldDelegate.active != active ||
      oldDelegate.flash != flash ||
      oldDelegate.degree != degree;
}
