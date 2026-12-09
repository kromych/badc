
address_retested_after_calls.x64:	file format elf64-x86-64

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

<movable>:
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	movq	(%rdi), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	retq

<enable>:
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	retq

<report>:
               	xorl	%eax, %eax
               	movl	$0x1, %ecx
               	cmpq	$0x0, (%rsi)
               	cmovneq	%rcx, %rax
               	retq

<check>:
               	pushq	%rax
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	callq	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edi
               	popq	%r11
               	jmp	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq

<main>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	<rip>, %rbx # <addr>
               	movq	<rip>, %r12 # <addr>
               	movq	<rip>, %r13 # <addr>
               	movq	<rip>, %r14 # <addr>
               	movq	<rip>, %r15 # <addr>
               	movq	<rip>, %rbp # <addr>
               	movq	<rip>, %r10 # <addr>
               	movq	%r10, 0x38(%rsp)
               	movq	<rip>, %r10 # <addr>
               	movq	%r10, 0x30(%rsp)
               	callq	<addr>
               	leal	(%rbx,%r12), %ecx
               	addl	%r13d, %ecx
               	addl	%r14d, %ecx
               	addl	%r15d, %ecx
               	addl	%ebp, %ecx
               	addl	0x38(%rsp), %ecx
               	addl	0x30(%rsp), %ecx
               	addl	%ecx, %eax
               	xorl	%ecx, %ecx
               	movl	$0x4, %edx
               	movl	<rip>, %esi # <addr>
               	cmpl	$0x2, %esi
               	cmovneq	%rdx, %rcx
               	addl	%ecx, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
