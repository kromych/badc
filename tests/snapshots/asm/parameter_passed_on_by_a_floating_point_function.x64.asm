
parameter_passed_on_by_a_floating_point_function.x64:	file format elf64-x86-64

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

<shared>:
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rbx, %rax
               	popq	%rbx
               	retq

<via_fp>:
               	pushq	%rax
               	movl	$0x1c8, %edi            # imm = 0x1C8
               	callq	<addr>
               	movslq	%eax, %rax
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	popq	%r11
               	retq

<main>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	movl	$0x7b, %edi
               	callq	<addr>
               	movq	%rax, %rbx
               	movl	$0x1c8, %edi            # imm = 0x1C8
               	callq	<addr>
               	cvttsd2si	%xmm0, %rdx
               	movsd	%xmm0, 0x18(%rsp)
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movsd	0x18(%rsp), %xmm0
               	cmpl	$0x7b, %ebx
               	sete	%cl
               	movzbq	%cl, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	cvttsd2si	%xmm0, %rax
               	cmpq	$0x1c8, %rax            # imm = 0x1C8
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
