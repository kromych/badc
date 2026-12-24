
inline_asm_x64_system_ext.x64:	file format elf64-x86-64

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
               	subq	$0x50, %rsp
               	pushq	%rbx
               	testl	%edi, %edi
               	jge	<addr>
               	leaq	0x40(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x18(%rsp), %rax
               	movq	$0x0, (%rax)
               	movq	$0x0, 0x20(%rsp)
               	movl	$0x0, 0x28(%rsp)
               	leaq	0x40(%rsp), %rax
               	xorl	%ecx, %ecx
               	invpcid	(%rax), %rcx
               	leaq	0x40(%rsp), %rax
               	xorl	%ecx, %ecx
               	invvpid	(%rax), %rcx
               	movl	$0x0, 0x30(%rsp)
               	leaq	0x38(%rsp), %rax
               	leaq	<rip>, %rcx
               	movl	(%rcx), %r10d
               	movl	%r10d, (%rax)
               	leaq	0x40(%rsp), %rax
               	xorl	%ecx, %ecx
               	invept	(%rax), %rcx
               	leaq	0x30(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	fnclex
               	fldl	(%rcx)
               	fdivl	(%rcx)
               	fmull	(%rcx)
               	fldl	(%rcx)
               	fsubp	%st, %st(1)
               	fistpl	(%rax)
               	wait
               	fninit
               	leaq	0x38(%rsp), %rcx
               	movl	$0x1, %edx
               	movzbl	(%rcx,%rdx), %eax
               	movsbq	(%rcx), %rax
               	movzwl	0x2(%rcx), %eax
               	movslq	%eax, %rax
               	xorl	%ecx, %ecx
               	xorl	%eax, %eax
               	invlpga
               	leaq	0x40(%rsp), %rsi
               	xorl	%eax, %eax
               	xorl	%edx, %edx
               	xorl	%ebx, %ebx
               	xorl	%ecx, %ecx
               	lock
               	cmpxchg16b	(%rsi)
               	leaq	0x20(%rsp), %rax
               	fldl	(%rax)
               	leaq	0x20(%rsp), %rax
               	fstpl	(%rax)
               	leaq	0x28(%rsp), %rax
               	ldmxcsr	(%rax)
               	leaq	0x28(%rsp), %rax
               	stmxcsr	(%rax)
               	leaq	0x18(%rsp), %rax
               	ljmpl	*(%rax)
               	pushw	%fs
               	pushw	%gs
               	popw	%gs
               	popw	%fs
               	movl	$0x2a, %eax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq
