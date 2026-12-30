
calls_that_repeat.x64:	file format elf64-x86-64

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

<counted>:
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	addl	$0x29, %eax
               	retq

<seen>:
               	movl	<rip>, %eax # <addr>
               	addl	$0x29, %eax
               	retq

<real>:
               	vfmsub213sd	<rip>, %xmm0, %xmm0 # xmm0 = (xmm0 * xmm0) - mem
               	vfmsub213sd	<rip>, %xmm0, %xmm0 # xmm0 = (xmm0 * xmm0) - mem
               	vfmsub213sd	<rip>, %xmm0, %xmm0 # xmm0 = (xmm0 * xmm0) - mem
               	vfmsub213sd	<rip>, %xmm0, %xmm0 # xmm0 = (xmm0 * xmm0) - mem
               	retq

<twice>:
               	movl	$0x6, <rip> # <addr>
               	xorl	%eax, %eax
               	retq

<with_effects>:
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%rax, %rbx
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%rax, %rbp
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%rax, %r14
               	movl	$0x2, %edi
               	callq	<addr>
               	leal	(%rbp,%rbp,2), %ecx
               	addl	%ebx, %ecx
               	leal	(%r14,%r14,4), %edx
               	addl	%edx, %ecx
               	imull	$0x7, %eax, %eax
               	addl	%ecx, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq

<reals>:
               	pushq	%rax
               	movl	$0x4, %edi
               	callq	<addr>
               	vfmadd132sd	<rip>, %xmm0, %xmm0 # xmm0 = (xmm0 * mem) + xmm0
               	popq	%r11
               	retq

<main>:
               	subq	$0x18, %rsp
               	movl	$0x6, %edi
               	callq	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x0, <rip> # <addr>
               	movl	$0x2, %edi
               	callq	<addr>
               	cmpl	$0x2ac, %eax            # imm = 0x2AC
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	movsd	%xmm0, 0x8(%rsp)
               	movsd	<rip>, %xmm0
               	movl	$0x4, %edi
               	callq	<addr>
               	vmulsd	<rip>, %xmm0, %xmm0
               	movsd	0x8(%rsp), %xmm14
               	ucomisd	%xmm0, %xmm14
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
