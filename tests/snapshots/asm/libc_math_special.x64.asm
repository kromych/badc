
libc_math_special.x64:	file format elf64-x86-64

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

<main>:
               	pushq	%rax
               	xorps	%xmm0, %xmm0
               	callq	<addr>
               	xorps	%xmm1, %xmm1
               	subsd	%xmm1, %xmm0
               	comisd	%xmm0, %xmm1
               	jbe	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0
               	movsd	<rip>, %xmm1
               	comisd	%xmm0, %xmm1
               	ja	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	xorps	%xmm0, %xmm0
               	callq	<addr>
               	cvtss2sd	%xmm0, %xmm0
               	xorps	%xmm1, %xmm1
               	subsd	%xmm1, %xmm0
               	comisd	%xmm0, %xmm1
               	jbe	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0
               	movsd	<rip>, %xmm1
               	comisd	%xmm0, %xmm1
               	ja	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
