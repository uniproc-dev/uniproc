, classified AS (SELECT s.id,s.tid,
CASE WHEN f.etw_stackwalk THEN '00 ETW stack collection'
WHEN f.recording THEN '01 Recording Perfetto'
WHEN f.virtual_plan OR f.virtual_realize THEN '02 Virtualized table realization'
WHEN f.process_view THEN '03 Processes view grouping sorting'
WHEN f.reconcile THEN '04 Other Reactor reconcile apply'
WHEN f.processes THEN '05 Process rows background'
WHEN f.services THEN '06 Services report processing'
WHEN f.transport THEN '07 IPC report transport'
WHEN f.chart THEN '08 Chart'
WHEN f.trace_runtime THEN '09 Other trace runtime'
WHEN f.xaml_timer THEN '10 Native XAML timer unresolved'
ELSE '11 Other native runtime unresolved' END category
FROM selected s JOIN flags f ON f.sample_id=s.id)
SELECT category,COUNT(*) samples,ROUND(COUNT(*)*100.0/__ACTUAL_COUNT__,2) share_pct,SUM(tid=8928) ui_samples FROM classified GROUP BY category ORDER BY category
