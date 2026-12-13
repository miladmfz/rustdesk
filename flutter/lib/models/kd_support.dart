import 'dart:async';
import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;
import 'package:url_launcher/url_launcher_string.dart';

const kdOrigin = 'https://5.160.152.174';
const kdMethod = 'kdSupportEvent';

class SupportPortal {
  static String _cookie = '';
  static final agent = ValueNotifier<String>('');
  static final failed = ValueNotifier<bool>(false);
  static final _tracked = <String, String>{};
  static Future<void> _queue = Future.value();

  static void clear() {
    agent.value = '';
    _cookie = '';
    _tracked.clear();
  }

  static Future<Map<String, dynamic>> request(String path, [Map? body]) async {
    final cookie = _cookie;
    final req = http.Request(
      body == null ? 'GET' : 'POST',
      Uri.parse('$kdOrigin$path'),
    );
    req.followRedirects = false;
    req.headers.addAll({
      'Origin': kdOrigin,
      'Content-Type': 'application/json',
      if (cookie.isNotEmpty) 'Cookie': cookie,
    });
    if (body != null) req.bodyBytes = utf8.encode(jsonEncode(body));
    final res = await http.Response.fromStream(
      await req.send().timeout(const Duration(seconds: 8)),
    ).timeout(const Duration(seconds: 10));
    if (res.statusCode != 200) {
      if (res.statusCode == 401 && cookie == _cookie) clear();
      throw StateError('Request failed');
    }
    final data = jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;
    if (path == '/login') {
      final next = res.headers['set-cookie']?.split(';').first ?? '';
      if (!next.startsWith('__Host-kd=')) throw StateError('Missing session');
      _cookie = next;
      agent.value = data['who'] as String;
      failed.value = false;
    }
    return data;
  }

  static void receive(String value) {
    if (_cookie.isEmpty) return;
    final session = _cookie;
    _queue = _queue
        .then((_) async {
          if (session != _cookie) return;
          final row = jsonDecode(value) as Map<String, dynamic>;
          final sid = row['sid'] as String;
          final op = row['op'];
          if (op != 'start' && _tracked[sid] != session) return;
          await request('/event', row);
          if (session != _cookie) return;
          if (op == 'start') _tracked[sid] = session;
          if (op == 'end') _tracked.remove(sid);
        })
        .catchError((Object e) {
          failed.value = true;
        });
  }
}

class SupportButton extends StatelessWidget {
  final void Function(String) onConnect;
  const SupportButton({super.key, required this.onConnect});
  @override
  Widget build(BuildContext context) => ValueListenableBuilder<String>(
    valueListenable: SupportPortal.agent,
    builder: (context, user, _) => ValueListenableBuilder<bool>(
      valueListenable: SupportPortal.failed,
      builder: (context, error, _) => IconButton(
        tooltip: error
            ? 'خطای گزارش جلسه'
            : user.isEmpty
            ? 'مدیریت پشتیبانی کوثر'
            : 'ارسال گزارش فعال · $user',
        icon: Icon(
          error ? Icons.warning_amber : Icons.support_agent,
          color: error
              ? Colors.orange
              : user.isEmpty
              ? null
              : Colors.teal,
        ),
        onPressed: () => showDialog<void>(
          context: context,
          builder: (_) => SupportDialog(onConnect: onConnect),
        ),
      ),
    ),
  );
}

class SupportDialog extends StatefulWidget {
  final void Function(String) onConnect;
  const SupportDialog({super.key, required this.onConnect});
  @override
  State<SupportDialog> createState() => _SupportDialogState();
}

class _SupportDialogState extends State<SupportDialog> {
  final user = TextEditingController(), pw = TextEditingController();
  List rows = [];
  String query = '', error = '';
  bool busy = false;
  @override
  void initState() {
    super.initState();
    if (SupportPortal.agent.value.isNotEmpty) load();
  }

  @override
  void dispose() {
    user.dispose();
    pw.dispose();
    super.dispose();
  }

  Future<void> load() async {
    if (busy) return;
    setState(() {
      busy = true;
      error = '';
    });
    try {
      if (SupportPortal.agent.value.isEmpty) {
        await SupportPortal.request('/login', {
          'name': user.text.trim(),
          'password': pw.text,
          'desktop': true,
        });
      }
      final data = await SupportPortal.request('/devices');
      rows = (data['items'] as List).where((e) => e['online'] == true).toList();
    } catch (_) {
      error = 'ورود یا دریافت فهرست انجام نشد.';
      rows = [];
    } finally {
      if (mounted) {
        pw.clear();
        setState(() {
          busy = false;
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final name = SupportPortal.agent.value;
    final list = rows
        .where(
          (e) => "${e['id']} ${e['name']} ${e['customer']}".contains(query),
        )
        .toList();
    return Directionality(
      textDirection: TextDirection.rtl,
      child: AlertDialog(
        title: Text('پشتیبانی کوثر $name'),
        content: SizedBox(
          width: 470,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Text(
                'پس از ورود، مشخصات دستگاه مقصد، زمان جلسات مجاز و آمار انتقال فایل برای سرپرست ثبت می‌شود. محتوای فایل ارسال نمی‌شود.',
              ),
              if (error.isNotEmpty)
                Text(error, style: const TextStyle(color: Colors.red)),
              if (busy) const LinearProgressIndicator(),
              if (name.isEmpty) ...[
                TextField(
                  controller: user,
                  decoration: const InputDecoration(labelText: 'نام کاربری'),
                ),
                TextField(
                  controller: pw,
                  obscureText: true,
                  enableSuggestions: false,
                  autocorrect: false,
                  decoration: const InputDecoration(labelText: 'رمز پنل'),
                ),
              ] else ...[
                TextField(
                  decoration: const InputDecoration(
                    labelText: 'جست‌وجوی دستگاه‌های آنلاین',
                  ),
                  onChanged: (v) => setState(() {
                    query = v;
                  }),
                ),
                Flexible(
                  child: ListView.builder(
                    shrinkWrap: true,
                    itemCount: list.length,
                    itemBuilder: (context, i) {
                      final row = list[i];
                      return ListTile(
                        title: Text(row['name']),
                        subtitle: Text(row['id']),
                        trailing: TextButton(
                          onPressed: () {
                            Navigator.pop(context);
                            widget.onConnect(row['id']);
                          },
                          child: const Text('اتصال'),
                        ),
                      );
                    },
                  ),
                ),
              ],
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () =>
                launchUrlString(kdOrigin, mode: LaunchMode.externalApplication),
            child: const Text('پنل کامل'),
          ),
          if (name.isNotEmpty)
            TextButton(
              onPressed: () async {
                try {
                  await SupportPortal.request('/logout', {});
                } catch (_) {}
                SupportPortal.clear();
                if (mounted)
                  setState(() {
                    rows = [];
                  });
              },
              child: const Text('خروج'),
            ),
          TextButton(
            onPressed: busy ? null : load,
            child: Text(name.isEmpty ? 'ورود' : 'تازه‌سازی'),
          ),
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('بستن'),
          ),
        ],
      ),
    );
  }
}
