; 安装位置不做盘符限制：只要目标目录可写即可安装，C 盘用户目录同样允许。
; 宏本身必须保留，Tauri 的 NSIS 模板里固定插入 NSIS_HOOK_PREINSTALL。
!macro NSIS_HOOK_PREINSTALL
!macroend
