;; VidCraft example plugin — appends " [wasm]" to the input bytes.
;; Install:  vidcraft plugin install plugins/example-text-suffix/text-suffix.wat
;; ABI: memory, vidcraft_alloc(i32)->i32, vidcraft_process(i32,i32)->i64
(module
  (memory (export "memory") 1)
  (global $bump (mut i32) (i32.const 1024))

  (func $alloc (param $size i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $bump))
    (global.set $bump
      (i32.add (local.get $p)
               (i32.and (i32.add (local.get $size) (i32.const 15)) (i32.const -16))))
    (local.get $p))

  (func (export "vidcraft_alloc") (param $size i32) (result i32)
    (call $alloc (local.get $size)))

  (func (export "vidcraft_process") (param $ptr i32) (param $len i32) (result i64)
    (local $out i32)
    (local $i i32)
    (local.set $out (call $alloc (i32.add (local.get $len) (i32.const 8))))
    (block $done
      (loop $loop
        (br_if $done (i32.ge_u (local.get $i) (local.get $len)))
        (i32.store8
          (i32.add (local.get $out) (local.get $i))
          (i32.load8_u (i32.add (local.get $ptr) (local.get $i))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $loop)))
    ;; append " [wasm]" (7 bytes)
    (i32.store8 (i32.add (local.get $out) (local.get $len)) (i32.const 32))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 1))) (i32.const 91))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 2))) (i32.const 119))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 3))) (i32.const 97))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 4))) (i32.const 115))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 5))) (i32.const 109))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 6))) (i32.const 93))
    (i64.or
      (i64.shl (i64.extend_i32_u (local.get $out)) (i64.const 32))
      (i64.extend_i32_u (i32.add (local.get $len) (i32.const 7))))
  )
)
