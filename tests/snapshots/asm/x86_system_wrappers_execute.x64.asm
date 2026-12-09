
x86_system_wrappers_execute.x64:	file format elf64-x86-64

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
               	subq	$0x20, %rsp
               	pushq	%rbx
               	sfence
               	lfence
               	mfence
               	xorl	%eax, %eax
               	movl	$0x1, %ecx
               	movq	%rax, %r10
               	movq	%rcx, %rax
               	movq	%r10, %rcx
               	cpuid
               	testl	$0x8000000, %ecx        # imm = 0x8000000
               	je	<addr>
               	xorl	%ecx, %ecx
               	xgetbv
               	shlq	$0x20, %rdx
               	orl	%eax, %edx
               	andl	$0x3, %edx
               	cmpl	$0x3, %edx
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	$0x80000000, %ecx       # imm = 0x80000000
               	movq	%rax, %r10
               	movq	%rcx, %rax
               	movq	%r10, %rcx
               	cpuid
               	cmpl	$0x80000001, %eax       # imm = 0x80000001
               	jb	<addr>
               	xorl	%eax, %eax
               	movl	$0x80000001, %ecx       # imm = 0x80000001
               	movq	%rax, %r10
               	movq	%rcx, %rax
               	movq	%r10, %rcx
               	cpuid
               	testl	$0x8000000, %edx        # imm = 0x8000000
               	je	<addr>
               	movl	$0xdeadbeef, 0x18(%rsp) # imm = 0xDEADBEEF
               	rdtscp
               	movl	%ecx, 0x18(%rsp)
               	movq	%rdx, %rsi
               	movl	%eax, %eax
               	shlq	$0x20, %rsi
               	orq	%rax, %rsi
               	rdtscp
               	movl	%eax, %eax
               	shlq	$0x20, %rdx
               	orq	%rax, %rdx
               	movl	0x18(%rsp), %eax
               	cmpl	$0xdeadbeef, %eax       # imm = 0xDEADBEEF
               	je	<addr>
               	cmpl	$0xdeadbeef, %ecx       # imm = 0xDEADBEEF
               	je	<addr>
               	testq	%rsi, %rsi
               	jne	<addr>
               	testq	%rdx, %rdx
               	jne	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	pushfq
               	popq	%rax
               	testb	$0x2, %al
               	je	<addr>
               	testl	$0x200, %eax            # imm = 0x200
               	je	<addr>
               	testl	$0x400, %eax            # imm = 0x400
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movq	%rax, %rcx
               	xorq	$0x200000, %rcx         # imm = 0x200000
               	pushq	%rcx
               	popfq
               	pushfq
               	popq	%rcx
               	pushq	%rax
               	popfq
               	xorl	%eax, %ecx
               	testl	$0x200000, %ecx         # imm = 0x200000
               	je	<addr>
               	pushfq
               	popq	%rcx
               	xorl	%eax, %ecx
               	testl	$0x200000, %ecx         # imm = 0x200000
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
