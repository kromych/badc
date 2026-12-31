
int128_shift.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	ldr	x5, [x0, #0x18]
               	mov	x1, #0x0                // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	orr	x6, x1, x0
               	mov	x8, #-0x8000000000000000 // =-9223372036854775808
               	mov	x9, #0x1                // =1
               	adrp	x10, <addr>
               	add	x10, x10, <lo12>
               	adrp	x11, <addr>
               	add	x11, x11, <lo12>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, x1, lsl #2
               	ldrsw	x0, [x0]
               	and	x3, x0, #0x7f
               	and	x2, x0, #0x3f
               	mov	x0, #0x3f               // =63
               	sub	x7, x0, x2
               	lsr	x0, x3, #6
               	neg	x4, x0
               	mvn	x3, x4
               	lsl	x0, x6, x2
               	lsr	x12, x6, x7
               	lsl	x13, x5, x2
               	orr	x12, x13, x12, lsr #1
               	and	x13, x0, x3
               	and	x12, x12, x3
               	and	x0, x0, x4
               	orr	x12, x12, x0
               	ldr	x14, [x10, x1, lsl #3]
               	ldr	x15, [x11, x1, lsl #3]
               	add	x0, x1, #0x14
               	cmp	x13, x14
               	b.ne	<addr>
               	cmp	x12, x15
               	b.ne	<addr>
               	lsr	x0, x5, x2
               	lsl	x12, x5, x7
               	lsr	x13, x6, x2
               	orr	x12, x13, x12, lsl #1
               	and	x12, x12, x3
               	and	x13, x0, x4
               	orr	x12, x12, x13
               	and	x13, x0, x3
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x14, [x0, x1, lsl #3]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x15, [x0, x1, lsl #3]
               	add	x0, x1, #0x1e
               	cmp	x12, x14
               	b.ne	<addr>
               	cmp	x13, x15
               	b.ne	<addr>
               	asr	x0, x8, x2
               	lsl	x7, x8, x7
               	lsr	x2, x9, x2
               	orr	x2, x2, x7, lsl #1
               	and	x2, x2, x3
               	and	x7, x0, x4
               	orr	x2, x2, x7
               	and	x0, x0, x3
               	orr	x3, x0, x4
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x4, [x0, x1, lsl #3]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x7, [x0, x1, lsl #3]
               	add	x0, x1, #0x28
               	cmp	x2, x4
               	b.ne	<addr>
               	cmp	x3, x7
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x6
               	b.lt	<addr>
               	mov	x17, #0x6677            // =26231
               	movk	x17, #0x4455, lsl #16
               	movk	x17, #0x2233, lsl #32
               	movk	x17, #0x11, lsl #48
               	cmp	x6, x17
               	b.ne	<addr>
               	mov	x17, #0xeeff            // =61183
               	movk	x17, #0xccdd, lsl #16
               	movk	x17, #0xaabb, lsl #32
               	movk	x17, #0x8899, lsl #48
               	cmp	x5, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	lsl	x0, x5, #1
               	mov	x17, #0xddfe            // =56830
               	movk	x17, #0x99bb, lsl #16
               	movk	x17, #0x5577, lsl #32
               	movk	x17, #0x1133, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	lsl	x0, x6, #63
               	mov	x1, #0xb33b             // =45883
               	movk	x1, #0xa22a, lsl #16
               	movk	x1, #0x9119, lsl #32
               	movk	x1, #0x8, lsl #48
               	orr	x1, x1, x5, lsl #63
               	mov	x17, #-0x8000000000000000 // =-9223372036854775808
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x17, #0xb33b            // =45883
               	movk	x17, #0xa22a, lsl #16
               	movk	x17, #0x9119, lsl #32
               	movk	x17, #0x8008, lsl #48
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	lsr	x0, x5, #1
               	mov	x17, #0xf77f            // =63359
               	movk	x17, #0xe66e, lsl #16
               	movk	x17, #0xd55d, lsl #32
               	movk	x17, #0x444c, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ret
               	lsr	x0, x5, #63
               	cmp	w0, #0x1
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrsw	x1, [x1, #0xc]
               	and	x2, x1, #0x7f
               	and	x1, x1, #0x3f
               	mov	x3, #0x3f               // =63
               	sub	x5, x3, x1
               	lsr	x2, x2, #6
               	neg	x2, x2
               	mvn	x3, x2
               	lsr	x4, x6, x1
               	lsl	x5, x6, x5
               	lsr	x1, x0, x1
               	orr	x1, x1, x5, lsl #1
               	and	x1, x1, x3
               	and	x2, x4, x2
               	orr	x1, x1, x2
               	and	x2, x4, x3
               	adrp	x3, <page>
               	ldr	x3, [x3, <lo12>]
               	cmp	x1, x3
               	b.ne	<addr>
               	cbz	x2, <addr>
               	mov	x0, #0xd                // =13
               	ret
               	ret
               	mov	x0, #0x9                // =9
               	ret
               	ret
               	ret
               	ret
