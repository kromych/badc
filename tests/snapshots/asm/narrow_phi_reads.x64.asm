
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
               	leaq	(%rdi,%rdi,2), %rax
               	incq	%rax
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
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %r13
               	xorl	%ebx, %ebx
               	movq	%rbx, %r12
               	movq	%rbx, %rdi
               	callq	<addr>
               	addq	%rax, %r12
               	andq	$0xff, %r12
               	incq	%rbx
               	cmpl	%r13d, %ebx
               	jl	<addr>
               	xorq	$0x2a, %r12
               	movq	%r12, %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	retq
               	movl	$0x2a, %eax
               	retq

<count_u8>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%edi, %eax
               	jge	<addr>
               	incq	%rcx
               	andq	$0xff, %rcx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<count_s8>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%edi, %eax
               	jge	<addr>
               	addq	$0x3, %rcx
               	movsbq	%cl, %rcx
               	incq	%rax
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
               	incq	%rax
               	retq

<join_unmasked>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	testl	%edi, %edi
               	cmovgq	%rsi, %rax
               	andq	$0xff, %rax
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
