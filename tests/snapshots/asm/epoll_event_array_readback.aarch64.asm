
epoll_event_array_readback.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	add	x0, sp, #0x30
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x38
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x80000            // =524288
               	bl	<addr>
               	mov	x20, x0
               	tbz	w20, #0x1f, <addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	mov	x0, #0x7788             // =30600
               	movk	x0, #0x5566, lsl #16
               	movk	x0, #0x3344, lsl #32
               	movk	x0, #0x1122, lsl #48
               	mov	x16, #0x2211            // =8721
               	movk	x16, #0x4433, lsl #16
               	movk	x16, #0x6655, lsl #32
               	movk	x16, #0x8877, lsl #48
               	str	x16, [sp, #0x28]
               	mov	x1, #0x1                // =1
               	str	w1, [sp, #0x40]
               	str	x0, [sp, #0x48]
               	ldrsw	x2, [sp, #0x30]
               	mov	x16, #0x7788            // =30600
               	movk	x16, #0x5566, lsl #16
               	movk	x16, #0x3344, lsl #32
               	movk	x16, #0x1122, lsl #48
               	str	x16, [sp, #0x20]
               	mov	x0, x20
               	add	x3, sp, #0x40
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	ldr	x16, [sp, #0x28]
               	str	x16, [sp, #0x48]
               	ldrsw	x2, [sp, #0x38]
               	mov	x0, x20
               	mov	x1, #0x1                // =1
               	add	x3, sp, #0x40
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	ldrsw	x0, [sp, #0x34]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x3c]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	b	<addr>
               	add	x2, sp, #0x50
               	str	x2, [sp, #0x18]
               	mov	x0, x20
               	mov	x1, x2
               	mov	x2, #0x2                // =2
               	mov	x3, #0x3e8              // =1000
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	x2, [sp, #0x18]
               	cmp	x0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	b	<addr>
               	add	x3, sp, #0x50
               	mov	x0, #0x0                // =0
               	mov	x21, x0
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.ge	<addr>
               	lsl	x1, x0, #4
               	add	x4, x2, x1
               	ldr	w4, [x4]
               	cmp	w4, #0x1
               	b.ne	<addr>
               	add	x1, x3, x1
               	ldr	x1, [x1, #0x8]
               	ldr	x17, [sp, #0x20]
               	cmp	x1, x17
               	b.ne	<addr>
               	orr	x21, x21, #0x1
               	b	<addr>
               	ldr	x17, [sp, #0x28]
               	cmp	x1, x17
               	b.ne	<addr>
               	orr	x21, x21, #0x2
               	b	<addr>
               	mov	x0, #0x8                // =8
               	b	<addr>
               	mov	x0, #0x7                // =7
               	b	<addr>
               	mov	x0, x20
               	bl	<addr>
               	ldrsw	x0, [sp, #0x30]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x34]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x38]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x3c]
               	bl	<addr>
               	cmp	w21, #0x3
               	mov	x17, #0x9               // =9
               	csel	x0, xzr, x17, eq
               	b	<addr>
