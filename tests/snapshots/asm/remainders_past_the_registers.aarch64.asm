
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
               	mov	x10, #0xcccd            // =52429
               	movk	x10, #0xcccc, lsl #16
               	movk	x10, #0xcccc, lsl #32
               	movk	x10, #0xcccc, lsl #48
               	mov	x3, #0x6                // =6
               	mov	x13, #0x1f              // =31
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	movk	x5, #0x5555, lsl #32
               	movk	x5, #0x5555, lsl #48
               	adrp	x9, <page>
               	and	x14, x0, #0x7
               	lsr	x6, x0, #1
               	umulh	x5, x6, x5
               	msub	x11, x5, x3, x0
               	b	<addr>
               	mov	x2, x4
               	mov	x4, x12
               	cmp	x4, x0
               	b.hs	<addr>
               	add	x12, x4, #0x1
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
               	add	x1, x1, x14
               	cmp	x6, x0
               	b.hs	<addr>
               	add	x2, x6, #0x1
               	str	x6, [x9, #0x20]
               	mov	x6, x2
               	b	<addr>
               	mov	x2, #0x1                // =1
               	sxtw	x6, w12
               	cmp	w2, w11
               	b.hs	<addr>
               	add	x15, x2, #0x1
               	str	x2, [x9, #0x20]
               	umulh	x2, x1, x10
               	lsr	x2, x2, #2
               	add	x2, x2, x2, lsl #2
               	sub	x7, x1, x2
               	add	x2, x1, #0x1
               	umulh	x5, x2, x10
               	lsr	x5, x5, #2
               	add	x5, x5, x5, lsl #2
               	sub	x8, x2, x5
               	mov	x2, x6
               	cbz	x2, <addr>
               	cmp	w7, #0x1
               	b.ne	<addr>
               	cbz	x8, <addr>
               	mov	x2, x3
               	mov	x2, x15
               	cmp	w2, w11
               	b.lo	<addr>
               	mov	x2, #0x0                // =0
               	cmp	w2, w11
               	b.hs	<addr>
               	add	x3, x2, #0x1
               	str	x2, [x9, #0x20]
               	cmp	x12, #0x1
               	b.eq	<addr>
               	mul	x1, x1, x13
               	mov	x2, x3
               	cmp	w2, w11
               	b.lo	<addr>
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
