
x86_cache_and_state_intrinsics.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	xorl	%edi, %edi
               	movl	$0x5, 0x8(%rsp)
               	leaq	0x8(%rsp), %r10
               	clflushopt	(%r10)
               	leaq	0x8(%rsp), %r10
               	prefetchw	(%r10)
               	movl	0x8(%rsp), %eax
               	movl	$0x1, %ecx
               	cmpl	$0x5, %eax
               	cmovneq	%rcx, %rdi
               	fxsave	<rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x1, %eax
               	shll	$0x8, %ecx
               	movzbq	(%rdx,%rax), %rsi
               	orl	%esi, %ecx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	cmpl	$0x37f, %ecx            # imm = 0x37F
               	jne	<addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x3, %eax
               	shll	$0x8, %ecx
               	movzbq	0x18(%rdx,%rax), %rsi
               	orl	%esi, %ecx
               	decq	%rax
               	nopl	(%rax,%rax)
               	testl	%eax, %eax
               	jge	<addr>
               	andl	$0xffc0, %ecx           # imm = 0xFFC0
               	cmpl	$0x1f80, %ecx           # imm = 0x1F80
               	jne	<addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x3, %eax
               	shll	$0x8, %ecx
               	movzbq	0x1c(%rdx,%rax), %rsi
               	orl	%esi, %ecx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	orq	$0x2, %rdi
               	fxrstor	<rip> # <addr>
               	leaq	(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	(%rsp), %eax
               	andl	$0xffc0, %eax           # imm = 0xFFC0
               	movq	%rdi, %rcx
               	orq	$0x4, %rcx
               	cmpl	$0x1f80, %eax           # imm = 0x1F80
               	movq	%rdi, %rax
               	cmovneq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
