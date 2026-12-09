
fp_volatile_bank_across_calls.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<spread>:
               	vaddsd	<rip>, %xmm0, %xmm2
               	vaddsd	<rip>, %xmm0, %xmm3
               	vmulsd	%xmm2, %xmm3, %xmm2
               	vaddsd	<rip>, %xmm0, %xmm3
               	vaddsd	<rip>, %xmm0, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	vaddsd	<rip>, %xmm1, %xmm3
               	vaddsd	<rip>, %xmm1, %xmm4
               	vfmadd231sd	%xmm3, %xmm4, %xmm2 # xmm2 = (xmm4 * xmm3) + xmm2
               	vaddsd	<rip>, %xmm1, %xmm3
               	vaddsd	<rip>, %xmm1, %xmm4
               	vfmadd231sd	%xmm3, %xmm4, %xmm2 # xmm2 = (xmm4 * xmm3) + xmm2
               	vmulsd	%xmm1, %xmm0, %xmm3
               	vsubsd	%xmm1, %xmm0, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	vmulsd	<rip>, %xmm0, %xmm3
               	vmulsd	<rip>, %xmm1, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	vaddsd	%xmm1, %xmm0, %xmm3
               	vsubsd	%xmm0, %xmm1, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	vmulsd	<rip>, %xmm0, %xmm0
               	vmulsd	<rip>, %xmm1, %xmm1
               	vfmadd231sd	%xmm1, %xmm0, %xmm2 # xmm2 = (xmm0 * xmm1) + xmm2
               	movapd	%xmm2, %xmm0
               	retq

<across>:
               	subq	$0x88, %rsp
               	vmulsd	<rip>, %xmm0, %xmm14
               	movsd	%xmm14, 0x78(%rsp)
               	vmulsd	<rip>, %xmm0, %xmm14
               	movsd	%xmm14, 0x70(%rsp)
               	vmulsd	<rip>, %xmm0, %xmm14
               	movsd	%xmm14, 0x68(%rsp)
               	vmulsd	<rip>, %xmm0, %xmm14
               	movsd	%xmm14, 0x60(%rsp)
               	vmulsd	<rip>, %xmm1, %xmm14
               	movsd	%xmm14, 0x58(%rsp)
               	vmulsd	<rip>, %xmm1, %xmm14
               	movsd	%xmm14, 0x50(%rsp)
               	vmulsd	<rip>, %xmm1, %xmm14
               	movsd	%xmm14, 0x48(%rsp)
               	vmulsd	<rip>, %xmm1, %xmm14
               	movsd	%xmm14, 0x40(%rsp)
               	vaddsd	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x38(%rsp)
               	vsubsd	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x30(%rsp)
               	vmulsd	%xmm1, %xmm0, %xmm14
               	movsd	%xmm14, 0x28(%rsp)
               	vaddsd	<rip>, %xmm0, %xmm14
               	movsd	%xmm14, 0x20(%rsp)
               	movsd	%xmm0, 0x10(%rsp)
               	movsd	%xmm1, 0x8(%rsp)
               	callq	<addr>
               	movsd	%xmm0, 0x18(%rsp)
               	movsd	0x10(%rsp), %xmm0
               	movsd	0x8(%rsp), %xmm1
               	movapd	%xmm1, %xmm15
               	movapd	%xmm0, %xmm1
               	movapd	%xmm15, %xmm0
               	callq	<addr>
               	movsd	0x18(%rsp), %xmm14
               	vaddsd	%xmm0, %xmm14, %xmm0
               	vaddsd	0x78(%rsp), %xmm0, %xmm0
               	movsd	0x70(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0x68(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0x60(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0x58(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0x50(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0x48(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0x40(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0x38(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0x30(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0x28(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	movsd	0x20(%rsp), %xmm14
               	vfmadd231sd	<rip>, %xmm14, %xmm0 # xmm0 = (xmm14 * mem) + xmm0
               	addq	$0x88, %rsp
               	retq

<main>:
               	pushq	%rax
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	xorl	%eax, %eax
               	shll	%eax
               	incl	%eax
               	popq	%r11
               	retq
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	xorl	%eax, %eax
               	shll	%eax
               	addl	$0x2, %eax
               	popq	%r11
               	retq
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
