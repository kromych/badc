
narrow_phi_reads.x64:	file format elf64-x86-64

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

<mix>:
               	leal	(%rdi,%rdi,2), %eax
               	incl	%eax
               	retq

<join_masked>:
               	xorl	%eax, %eax
               	movq	%rdi, %rcx
               	andq	$0xff, %rcx
               	cmpl	$0x80, %edi
               	cmovbq	%rcx, %rax
               	cmpl	$0x2a, %eax
               	setne	%al
               	movzbq	%al, %rax
               	retq

<loop_masked>:
               	testl	%edi, %edi
               	jle	<addr>
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %r14
               	xorl	%ebx, %ebx
               	movq	%rbx, %rbp
               	movq	%rbx, %rdi
               	callq	<addr>
               	addl	%eax, %ebp
               	andl	$0xff, %ebp
               	incl	%ebx
               	cmpl	%r14d, %ebx
               	jl	<addr>
               	xorl	$0x2a, %ebp
               	movq	%rbp, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	movl	$0x2a, %eax
               	retq

<count_u8>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%edi, %eax
               	jge	<addr>
               	incl	%ecx
               	andl	$0xff, %ecx
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<count_s8>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%edi, %eax
               	jge	<addr>
               	addl	$0x3, %ecx
               	movsbq	%cl, %rcx
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<join_u16>:
               	movl	$0x7, %eax
               	movq	%rdi, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	cmpl	$0x3e8, %edi            # imm = 0x3E8
               	cmovgq	%rcx, %rax
               	incl	%eax
               	retq

<join_unmasked>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	testl	%edi, %edi
               	cmovgq	%rsi, %rax
               	andl	$0xff, %eax
               	retq

<join_byte_as_signed>:
               	xorl	%eax, %eax
               	movq	%rdi, %rcx
               	andq	$0xff, %rcx
               	testl	%edi, %edi
               	cmovgq	%rcx, %rax
               	movsbq	%al, %rax
               	retq

<main>:
               	movl	$0x2a, %eax
               	retq
