
split_spilled_reload_run.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<hot>:
               	stp	x20, x21, [sp, #-0x60]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	mov	x1, #0x0                // =0
               	ldr	x8, [x0]
               	add	x2, x8, #0x1
               	ldr	x3, [x0, #0x8]
               	add	x3, x3, #0x2
               	ldr	x4, [x0, #0x10]
               	add	x4, x4, #0x3
               	ldr	x9, [x0, #0x18]
               	add	x5, x9, #0x4
               	ldr	x6, [x0, #0x20]
               	add	x6, x6, #0x5
               	ldr	x10, [x0, #0x28]
               	add	x7, x10, #0x6
               	ldr	x11, [x0, #0x30]
               	add	x15, x11, #0x7
               	ldr	x12, [x0, #0x38]
               	add	x20, x12, #0x8
               	eor	x21, x8, x9
               	ldr	x8, [x0, #0x8]
               	eor	x22, x8, x10
               	ldr	x9, [x0, #0x10]
               	eor	x23, x9, x11
               	ldr	x10, [x0, #0x18]
               	eor	x24, x10, x12
               	ldr	x11, [x0, #0x20]
               	ldr	x12, [x0]
               	add	x25, x11, x12
               	ldr	x11, [x0, #0x28]
               	add	x26, x11, x8
               	ldr	x8, [x0, #0x30]
               	add	x27, x8, x9
               	ldr	x0, [x0, #0x38]
               	add	x28, x0, x10
               	add	x8, x2, x2, lsl #1
               	add	x9, x3, x3, lsl #1
               	add	x10, x4, x4, lsl #1
               	add	x11, x5, x5, lsl #1
               	add	x12, x6, x6, lsl #1
               	add	x13, x7, x7, lsl #1
               	mov	x0, x1
               	add	x14, x2, x1
               	eor	x0, x0, x14
               	add	x0, x0, x8
               	eor	x14, x2, x0, lsr #3
               	sub	x0, x0, x14
               	add	x14, x3, x1
               	eor	x0, x0, x14
               	add	x0, x0, x9
               	eor	x14, x3, x0, lsr #3
               	sub	x0, x0, x14
               	add	x14, x4, x1
               	eor	x0, x0, x14
               	add	x0, x0, x10
               	eor	x14, x4, x0, lsr #3
               	sub	x0, x0, x14
               	add	x14, x5, x1
               	eor	x0, x0, x14
               	add	x0, x0, x11
               	eor	x14, x5, x0, lsr #3
               	sub	x0, x0, x14
               	add	x14, x6, x1
               	eor	x0, x0, x14
               	add	x0, x0, x12
               	eor	x14, x6, x0, lsr #3
               	sub	x0, x0, x14
               	add	x14, x7, x1
               	eor	x0, x0, x14
               	add	x0, x0, x13
               	eor	x14, x7, x0, lsr #3
               	sub	x0, x0, x14
               	add	x1, x1, #0x1
               	cmp	w1, #0x64
               	b.lo	<addr>
               	eor	x1, x2, x3
               	eor	x1, x1, x4
               	eor	x1, x1, x5
               	eor	x1, x1, x6
               	eor	x1, x1, x7
               	eor	x1, x1, x15
               	eor	x1, x1, x20
               	eor	x1, x1, x21
               	eor	x1, x1, x22
               	eor	x1, x1, x23
               	eor	x1, x1, x24
               	eor	x1, x1, x25
               	eor	x1, x1, x26
               	eor	x1, x1, x27
               	eor	x1, x1, x28
               	eor	x0, x0, x1
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	sub	x0, x29, #0x40
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	mov	x1, #0x64               // =100
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	mov	x2, #0x29               // =41
               	mov	x3, x1
               	b	<addr>
               	mov	w3, w1
               	add	x5, x3, #0x4
               	eor	x4, x4, x5
               	add	x4, x4, #0xc
               	lsr	x5, x4, #3
               	eor	x5, x5, #0x4
               	sub	x4, x4, x5
               	add	x5, x3, #0x7
               	eor	x4, x4, x5
               	add	x4, x4, #0x15
               	lsr	x5, x4, #3
               	eor	x5, x5, #0x7
               	sub	x4, x4, x5
               	add	x5, x3, #0xa
               	eor	x4, x4, x5
               	add	x4, x4, #0x1e
               	mov	x5, #0xa                // =10
               	eor	x5, x5, x4, lsr #3
               	sub	x4, x4, x5
               	add	x3, x3, #0xf
               	eor	x3, x4, x3
               	add	x3, x3, #0x2d
               	lsr	x4, x3, #3
               	eor	x4, x4, #0xf
               	sub	x3, x3, x4
               	mov	w1, w1
               	add	x4, x1, #0x12
               	eor	x3, x3, x4
               	add	x3, x3, #0x36
               	mov	x4, #0x12               // =18
               	eor	x4, x4, x3, lsr #3
               	sub	x3, x3, x4
               	add	x4, x1, #0x17
               	eor	x3, x3, x4
               	add	x3, x3, #0x45
               	mov	x4, #0x17               // =23
               	eor	x4, x4, x3, lsr #3
               	sub	x3, x3, x4
               	add	x4, x1, #0x1a
               	eor	x3, x3, x4
               	add	x3, x3, #0x4e
               	mov	x4, #0x1a               // =26
               	eor	x4, x4, x3, lsr #3
               	sub	x3, x3, x4
               	add	x4, x1, #0x1f
               	eor	x3, x3, x4
               	add	x3, x3, #0x5d
               	lsr	x4, x3, #3
               	eor	x4, x4, #0x1f
               	sub	x4, x3, x4
               	add	x1, x1, #0x1
               	subs	w2, w2, #0x1
               	b.ne	<addr>
               	mov	x17, #0x2c              // =44
               	eor	x1, x4, x17
               	eor	x4, x0, x1
               	mov	x0, #0x0                // =0
               	mov	x1, #0x28               // =40
               	mov	x2, x0
               	mov	w0, w0
               	add	x3, x0, #0x4
               	eor	x2, x2, x3
               	add	x2, x2, #0xc
               	lsr	x3, x2, #3
               	eor	x3, x3, #0x4
               	sub	x2, x2, x3
               	add	x3, x0, #0x7
               	eor	x2, x2, x3
               	add	x2, x2, #0x15
               	lsr	x3, x2, #3
               	eor	x3, x3, #0x7
               	sub	x2, x2, x3
               	add	x3, x0, #0xa
               	eor	x2, x2, x3
               	add	x2, x2, #0x1e
               	mov	x3, #0xa                // =10
               	eor	x3, x3, x2, lsr #3
               	sub	x2, x2, x3
               	add	x3, x0, #0xf
               	eor	x2, x2, x3
               	add	x2, x2, #0x2d
               	lsr	x3, x2, #3
               	eor	x3, x3, #0xf
               	sub	x2, x2, x3
               	add	x3, x0, #0x12
               	eor	x2, x2, x3
               	add	x2, x2, #0x36
               	mov	x3, #0x12               // =18
               	eor	x3, x3, x2, lsr #3
               	sub	x2, x2, x3
               	add	x3, x0, #0x17
               	eor	x2, x2, x3
               	add	x2, x2, #0x45
               	mov	x3, #0x17               // =23
               	eor	x3, x3, x2, lsr #3
               	sub	x2, x2, x3
               	add	x3, x0, #0x1a
               	eor	x2, x2, x3
               	add	x2, x2, #0x4e
               	mov	x3, #0x1a               // =26
               	eor	x3, x3, x2, lsr #3
               	sub	x2, x2, x3
               	add	x3, x0, #0x1f
               	eor	x2, x2, x3
               	add	x2, x2, #0x5d
               	lsr	x3, x2, #3
               	eor	x3, x3, #0x1f
               	sub	x2, x2, x3
               	add	x0, x0, #0x1
               	subs	w1, w1, #0x1
               	b.ne	<addr>
               	mov	x17, #0x2c              // =44
               	eor	x0, x2, x17
               	eor	x1, x4, x0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	and	x0, x1, #0xff
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
