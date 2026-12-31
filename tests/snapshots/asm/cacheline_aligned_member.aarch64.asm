
cacheline_aligned_member.aarch64:	file format elf64-littleaarch64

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
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	and	x0, x1, #0x3f
               	cbz	w0, <addr>
               	mov	x0, #0x11               // =17
               	ret
               	cbz	w0, <addr>
               	mov	x0, #0x12               // =18
               	ret
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	and	x0, x3, #0x3f
               	cbz	w0, <addr>
               	mov	x0, #0x13               // =19
               	ret
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x0, x2, #0x40
               	and	x0, x0, #0x3f
               	cbz	w0, <addr>
               	mov	x0, #0x14               // =20
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	and	x4, x0, #0x3f
               	cbz	w4, <addr>
               	mov	x0, #0x15               // =21
               	ret
               	cbz	w4, <addr>
               	mov	x0, #0x16               // =22
               	ret
               	add	x4, x0, #0x40
               	and	x4, x4, #0x3f
               	cbnz	w4, <addr>
               	cbnz	w4, <addr>
               	add	x4, x0, #0x80
               	and	x4, x4, #0x3f
               	cbnz	w4, <addr>
               	cbnz	w4, <addr>
               	add	x4, x0, #0xc0
               	and	x4, x4, #0x3f
               	cbnz	w4, <addr>
               	cbnz	w4, <addr>
               	mov	x4, #0xb                // =11
               	str	w4, [x1]
               	mov	x4, #0x21               // =33
               	str	w4, [x0, #0xc0]
               	mov	x4, #0x2c               // =44
               	str	w4, [x2, #0x40]
               	mov	x4, #0x37               // =55
               	str	w4, [x3]
               	ldrsw	x1, [x1]
               	cmp	w1, #0xb
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0xc0]
               	cmp	w0, #0x21
               	b.ne	<addr>
               	ldrsw	x0, [x2, #0x40]
               	cmp	w0, #0x2c
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0x17               // =23
               	ret
