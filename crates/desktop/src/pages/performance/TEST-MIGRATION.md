# Нативные тесты Performance

`performance.ps1` прошёл на финальных пинах в обычной сборке и с `panel-preview`.
Он проверяет начальное раскрытие Disks, CPU inventory, переключение разделов
SelectorBar, переходы между ресурсами, Temperature и Power с отсутствующими
и нулевыми значениями, Memory Processes, раскрытие Other processes,
возврат с Settings, отключение и переподключение. В CPU и Memory сценарий
проверяет смену видимых графиков и таблиц по соответствующим данным и подписям.
`performance-presentation.ps1` прошёл проверку скрытой проекции Performance
и SidebarCharts, продолжения сбора метрик и восстановления выбранного Memory.

Обычный Guinea Harness в `crates/desktop/tests/performance_state.rs`
проверяет общую историю при скрытом окне и спящей области, а также совпадение
точек CPU composition с общей историей. Тесты в `participant_tests.rs`
проверяют точные PID, файловую команду для завершившегося образа, общие пины
и сохранение заданного периода после отказа и деактивации.

## CPU demand

`performance-cpu-demand.ps1` запускается общим приватным раннером с текущей
фикстурой `performance`. Журнал содержит фактические обновления
`ProcessChartState.active`. Сценарий проверяет полную последовательность
изменений при входе в CPU Processes, minimize/restore, переключении
CPU → Memory → CPU и входе в Details. После PressedAway он ждёт свежий
отчёт и повторно проверяет наличие таблицы. UIA-прогон не требует указателя.

## Отдельный прогон мыши и фокуса

Запускай по одному случаю только в отдельной тестовой сессии или одноразовой
Windows VM. Используй сборку с `native-ui-test` и helper `uia.ps1` общего
раннера. Лаунчер не переключает рабочий стол и не посылает мышь или клавиши.
Он сообщает, где требуется действие оператора, и сверяет UIA и журнал.
Для проверки деактивации заранее открой второе окно в той же сессии.

```powershell
./manual/performance-input.ps1 -Executable $fixture -UiaHelpers $uia -IsolatedTestSession -Case Kernel
./manual/performance-input.ps1 -Executable $fixture -UiaHelpers $uia -IsolatedTestSession -Case Participant
./manual/performance-input.ps1 -Executable $fixture -UiaHelpers $uia -IsolatedTestSession -Case Disk
```

- **Kernel**. Щёлкни правой кнопкой внутри CPU Overview вдали от краёв.
  Меню появляется у указателя. Сценарий вызывает Show kernel times через
  Invoke и проверяет, что сохранились CPU Overview и выключенный demand.
  После Invoke проверь, что под линией total появилась пунктирная линия
  kernel, а график остался на прежнем месте. Фикстура даёт 35% total и 12% kernel.
- **Participant**. В CPU Processes наведи указатель на строку
  fixture-worker.exe, затем на её полосу. Проверь подсветку в обе стороны.
  Следуй подсказкам по открытию контекстного меню. Скрипт сам проверяет набор
  команд для группы, завершившегося образа и одиночного процесса, точные PID
  RPC, Properties по сохранённому пути, Pin/Unpin и закрытие меню после
  переключения в другое окно. Период задаётся в актёре фикстурой до действий,
  после чего журнал должен показать тот же период. После отказа End Task
  проверь видимый TeachingTip с Access is denied и сохранённую инспекцию.
- **Disk**. Нажми на свободную часть фона строки disk-fixture.exe вне
  History, затем на цветную полосу ближе к правому краю History файла
  disk-fixture.bin. Проверь смену выделения на обеих строках. Фикстура
  рендерит штатные таблицы Disk и проверяет пару действий в точном порядке,
  обычный клик без Ctrl, PID 12, путь файла и отсутствие действий выбора
  периода. Дисковые данные полностью заданы фикстурой.
