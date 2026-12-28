
remainders_past_the_registers.aarch64:	file format elf64-littleaarch64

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

<f>:
               	mov	x1, #0x0                // =0
               	mov	x2, #0x5                // =5
               	mov	x4, #0x4                // =4
               	mov	x11, #0xcccd            // =52429
               	movk	x11, #0xcccc, lsl #16
               	movk	x11, #0xcccc, lsl #32
               	movk	x11, #0xcccc, lsl #48
               	mov	x3, #0x6                // =6
               	mov	x14, #0x1f              // =31
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	movk	x5, #0x5555, lsl #32
               	movk	x5, #0x5555, lsl #48
               	adrp	x10, <page>
               	and	x15, x0, #0x7
               	lsr	x6, x0, #1
               	umulh	x5, x6, x5
               	msub	x12, x5, x3, x0
               	b	<addr>
               	mov	x2, x4
               	mov	x4, x13
               	cmp	x4, x0
               	b.hs	<addr>
               	add	x13, x4, #0x1
               	mov	x6, #0x1                // =1
               	mov	x3, #0x0                // =0
               	mov	x2, x3
               	cmp	x2, x0
               	b.hs	<addr>
               	cmp	x4, #0x0
               	mov	x16, #0x1               // =1
               	csel	x1, x16, x1, ne
               	add	x2, x2, #0x1
               	cmp	x2, x0
               	b.lo	<addr>
               	add	x1, x1, x15
               	cmp	x6, x0
               	b.hs	<addr>
               	add	x2, x6, #0x1
               	str	x6, [x10, #0x20]
               	mov	x6, x2
               	b	<addr>
               	mov	x8, #0x1                // =1
               	sxtw	x7, w13
               	cmp	w8, w12
               	b.hs	<addr>
               	add	x5, x8, #0x1
               	str	x8, [x10, #0x20]
               	mov	x2, #0x1                // =1
               	mov	x8, x5
               	cbz	x2, <addr>
               	umulh	x2, x1, x11
               	lsr	x2, x2, #2
               	add	x2, x2, x2, lsl #2
               	sub	x5, x1, x2
               	add	x2, x1, #0x1
               	umulh	x6, x2, x11
               	lsr	x6, x6, #2
               	add	x6, x6, x6, lsl #2
               	sub	x9, x2, x6
               	mov	x2, x7
               	cbz	x2, <addr>
               	cmp	w5, #0x1
               	b.ne	<addr>
               	cbz	x9, <addr>
               	mov	x2, x3
               	b	<addr>
               	mov	x2, #0x0                // =0
               	mov	x3, #0x0                // =0
               	mov	x2, x3
               	cmp	w2, w12
               	b.hs	<addr>
               	add	x6, x2, #0x1
               	str	x2, [x10, #0x20]
               	mov	x5, #0x1                // =1
               	mov	x2, x6
               	cbz	x5, <addr>
               	cmp	x13, #0x1
               	b.eq	<addr>
               	mul	x1, x1, x14
               	cmp	w2, w12
               	b.lo	<addr>
               	mov	x5, x3
               	b	<addr>
               	add	x0, x1, x2
               	ret

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x0, #0x7                // =7
               	bl	<addr>
               	mov	x20, x0
               	cmp	x20, #0xfe
               	b.eq	<addr>
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	x20, #0xfe
               	cset	x0, ne
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
