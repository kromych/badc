
clang_os_log_format_builtins.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	strh	wzr, [sp, #0x18]
               	add	x0, sp, #0x18
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x100              // =256
               	movk	x0, #0x400, lsl #16
               	movk	x0, #0x3344, lsl #32
               	movk	x0, #0x1122, lsl #48
               	str	x0, [sp, #0x18]
               	add	x0, sp, #0x18
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0xff00            // =-65280
               	movk	x0, #0x400, lsl #16
               	movk	x0, #0xfffe, lsl #32
               	str	x0, [sp, #0x18]
               	add	x0, sp, #0x18
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x100              // =256
               	movk	x0, #0x800, lsl #16
               	movk	x0, #0xeeee, lsl #32
               	movk	x0, #0xeeee, lsl #48
               	str	x0, [sp, #0x10]
               	mov	x0, #0x4000000000000000 // =4611686018427387904
               	stur	x0, [sp, #0x14]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x100              // =256
               	movk	x0, #0x800, lsl #16
               	movk	x0, #0xeeee, lsl #32
               	movk	x0, #0xeeee, lsl #48
               	str	x0, [sp, #0x10]
               	mov	x0, #0x708              // =1800
               	movk	x0, #0x506, lsl #16
               	movk	x0, #0x304, lsl #32
               	movk	x0, #0x102, lsl #48
               	stur	x0, [sp, #0x14]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1111111111111112 // =-1229782938247303442
               	str	x0, [sp, #0x10]
               	mov	x0, #0x102              // =258
               	movk	x0, #0x820, lsl #16
               	str	w0, [sp, #0x10]
               	mov	x0, #0x1234             // =4660
               	stur	x0, [sp, #0x14]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1111111111111112 // =-1229782938247303442
               	str	x0, [sp, #0x10]
               	mov	x0, #0x102              // =258
               	movk	x0, #0x822, lsl #16
               	str	w0, [sp, #0x10]
               	mov	x0, #0x1234             // =4660
               	stur	x0, [sp, #0x14]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x101              // =257
               	movk	x0, #0x401, lsl #16
               	movk	x0, #0x7, lsl #32
               	str	x0, [sp, #0x18]
               	add	x0, sp, #0x18
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1111111111111112 // =-1229782938247303442
               	str	x0, [sp, #0x10]
               	mov	x0, #0x103              // =259
               	movk	x0, #0x825, lsl #16
               	str	w0, [sp, #0x10]
               	mov	x0, #0x1234             // =4660
               	stur	x0, [sp, #0x14]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1111111111111112 // =-1229782938247303442
               	str	x0, [sp, #0x10]
               	mov	x0, #0x202              // =514
               	movk	x0, #0x410, lsl #16
               	movk	x0, #0x5, lsl #32
               	str	x0, [sp, #0x8]
               	mov	x0, #0x820              // =2080
               	strh	w0, [sp, #0x10]
               	mov	x0, #0x1234             // =4660
               	stur	x0, [sp, #0x12]
               	add	x0, sp, #0x8
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x12               // =18
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1111111111111112 // =-1229782938247303442
               	str	x0, [sp, #0x10]
               	mov	x0, #0x203              // =515
               	movk	x0, #0x411, lsl #16
               	movk	x0, #0x10, lsl #32
               	str	x0, [sp, #0x8]
               	mov	x0, #0x821              // =2081
               	strh	w0, [sp, #0x10]
               	mov	x0, #0x1234             // =4660
               	stur	x0, [sp, #0x12]
               	add	x0, sp, #0x8
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x12               // =18
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1111111111111112 // =-1229782938247303442
               	str	x0, [sp, #0x10]
               	mov	x0, #0x202              // =514
               	movk	x0, #0x410, lsl #16
               	movk	x0, #0x3, lsl #32
               	str	x0, [sp, #0x8]
               	mov	x0, #0x830              // =2096
               	strh	w0, [sp, #0x10]
               	mov	x0, #0x99               // =153
               	stur	x0, [sp, #0x12]
               	add	x0, sp, #0x8
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x12               // =18
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x102              // =258
               	movk	x0, #0x62, lsl #16
               	str	w0, [sp, #0x18]
               	add	x0, sp, #0x18
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1111111111111112 // =-1229782938247303442
               	str	x0, [sp, #0x10]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x202              // =514
               	movk	x1, #0x870, lsl #16
               	movk	x1, #0x6261, lsl #32
               	str	x1, [sp, #0x8]
               	str	wzr, [sp, #0x10]
               	mov	x1, #0x402              // =1026
               	strh	w1, [sp, #0x14]
               	stur	w0, [sp, #0x16]
               	add	x0, sp, #0x8
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x12               // =18
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x301              // =769
               	movk	x0, #0x400, lsl #16
               	movk	x0, #0x4, lsl #32
               	str	x0, [sp, #0x8]
               	mov	x0, #0x400              // =1024
               	movk	x0, #0x5, lsl #16
               	movk	x0, #0x401, lsl #48
               	str	x0, [sp, #0x10]
               	mov	x0, #0x6                // =6
               	str	w0, [sp, #0x18]
               	add	x0, sp, #0x8
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x14               // =20
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xeeee             // =61166
               	movk	x0, #0xeeee, lsl #16
               	str	w0, [sp, #0x18]
               	mov	x0, #0x200              // =512
               	movk	x0, #0x400, lsl #16
               	movk	x0, #0x8, lsl #32
               	str	x0, [sp, #0x10]
               	mov	x0, #0x400              // =1024
               	mov	x1, #0x9                // =9
               	strh	w0, [sp, #0x18]
               	stur	w1, [sp, #0x1a]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xe                // =14
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1111111111111112 // =-1229782938247303442
               	str	x0, [sp, #0x10]
               	mov	x0, #0x102              // =258
               	movk	x0, #0x830, lsl #16
               	str	w0, [sp, #0x10]
               	mov	x0, #0x99               // =153
               	stur	x0, [sp, #0x14]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x100              // =256
               	movk	x0, #0x400, lsl #16
               	movk	x0, #0x1, lsl #32
               	str	x0, [sp, #0x18]
               	add	x0, sp, #0x18
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x100              // =256
               	movk	x0, #0x400, lsl #16
               	movk	x0, #0x1, lsl #32
               	str	x0, [sp, #0x18]
               	add	x0, sp, #0x18
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x2, x1, #0x1
               	add	x1, x2, #0x1
               	str	w1, [x0, #0x20]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	and	x2, x2, #0xff
               	cmp	w2, #0x1
               	b.ne	<addr>
               	and	x1, x1, #0xff
               	cmp	w1, #0x2
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x0                // =0
               	mov	x2, #0x1                // =1
               	str	w2, [x0, #0x20]
               	mov	x0, x1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
