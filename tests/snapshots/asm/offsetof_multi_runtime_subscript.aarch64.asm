
offsetof_multi_runtime_subscript.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<main>:
               	mov	x2, #0x0                // =0
               	mov	x3, #0x7                // =7
               	mov	x4, #0xe                // =14
               	mul	x0, x2, x3
               	lsl	x1, x0, #1
               	add	x5, x1, #0x2
               	mul	x1, x2, x4
               	add	x6, x1, #0x2
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x5, x0, #0x1
               	lsl	x5, x5, #1
               	add	x5, x5, #0x2
               	add	x6, x1, #0x4
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x5, x0, #0x2
               	lsl	x5, x5, #1
               	add	x5, x5, #0x2
               	add	x6, x1, #0x6
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x5, x0, #0x3
               	lsl	x5, x5, #1
               	add	x5, x5, #0x2
               	add	x6, x1, #0x8
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x5, x0, #0x4
               	lsl	x5, x5, #1
               	add	x5, x5, #0x2
               	add	x6, x1, #0xa
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x5, x0, #0x5
               	lsl	x5, x5, #1
               	add	x5, x5, #0x2
               	add	x6, x1, #0xc
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x0, x0, #0x6
               	lsl	x0, x0, #1
               	add	x0, x0, #0x2
               	add	x1, x1, #0xe
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x5
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	mov	x4, #0x18               // =24
               	add	x2, x0, x0, lsl #1
               	lsl	x3, x2, #1
               	lsl	x1, x3, #2
               	add	x5, x1, #0x48
               	mul	x1, x0, x4
               	add	x6, x1, #0x48
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x3, x3, #0x1
               	lsl	x3, x3, #2
               	add	x3, x3, #0x48
               	add	x5, x1, #0x4c
               	cmp	w5, w3
               	b.ne	<addr>
               	add	x3, x2, #0x1
               	lsl	x3, x3, #1
               	lsl	x5, x3, #2
               	add	x5, x5, #0x48
               	add	x6, x1, #0x50
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x3, x3, #0x1
               	lsl	x3, x3, #2
               	add	x3, x3, #0x48
               	add	x5, x1, #0x54
               	cmp	w5, w3
               	b.ne	<addr>
               	add	x2, x2, #0x2
               	lsl	x2, x2, #1
               	lsl	x3, x2, #2
               	add	x3, x3, #0x48
               	add	x5, x1, #0x58
               	cmp	w5, w3
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	lsl	x2, x2, #2
               	add	x2, x2, #0x48
               	add	x1, x1, #0x5c
               	cmp	w1, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x2, #0x0                // =0
               	mov	x4, #0x34               // =52
               	mul	x1, x2, x4
               	add	x0, x1, #0xac
               	add	x3, x0, #0x4
               	add	x5, x1, #0xb0
               	cmp	w5, w3
               	b.ne	<addr>
               	add	x3, x0, #0x8
               	add	x5, x1, #0xb4
               	cmp	w5, w3
               	b.ne	<addr>
               	add	x5, x0, #0xc
               	add	x3, x1, #0xc
               	add	x6, x3, #0xac
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x5, x0, #0x10
               	add	x6, x3, #0xb0
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x5, x0, #0x14
               	add	x3, x3, #0xb4
               	cmp	w3, w5
               	b.ne	<addr>
               	add	x5, x0, #0x18
               	add	x3, x1, #0x18
               	add	x6, x3, #0xac
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x5, x0, #0x1c
               	add	x6, x3, #0xb0
               	cmp	w6, w5
               	b.ne	<addr>
               	add	x5, x0, #0x20
               	add	x3, x3, #0xb4
               	cmp	w3, w5
               	b.ne	<addr>
               	add	x3, x0, #0x24
               	add	x1, x1, #0x24
               	add	x5, x1, #0xac
               	cmp	w5, w3
               	b.ne	<addr>
               	add	x3, x0, #0x28
               	add	x5, x1, #0xb0
               	cmp	w5, w3
               	b.ne	<addr>
               	add	x0, x0, #0x2c
               	add	x1, x1, #0xb4
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x3
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0x6                // =6
               	ret
               	mov	x0, #0x2                // =2
               	ret
               	mov	x0, #0x1                // =1
               	ret
