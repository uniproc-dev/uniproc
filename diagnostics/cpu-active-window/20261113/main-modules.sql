SELECT m.name AS module, COUNT(*) AS samples,
  ROUND(100.0 * COUNT(*) / (
    SELECT COUNT(*) FROM perf_sample s
    JOIN thread t USING (utid) JOIN process p USING (upid)
    WHERE p.pid = 35720 AND t.tid = 24876
  ), 2) AS pct_main_samples
FROM perf_sample s
JOIN thread t USING (utid) JOIN process p USING (upid)
JOIN stack_profile_callsite c ON c.id = s.callsite_id
JOIN stack_profile_frame f ON f.id = c.frame_id
LEFT JOIN stack_profile_mapping m ON m.id = f.mapping
WHERE p.pid = 35720 AND t.tid = 24876
GROUP BY m.name ORDER BY samples DESC;
